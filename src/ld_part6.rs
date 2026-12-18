#[no_mangle]
pub unsafe extern "C" fn ld_main(sp: usize) -> ! {
    MAIN_SP = sp;
    let p = sp as *const usize;
    ARGC = *p;
    ARGV = p.add(1) as *const *const u8;
    ENVP = ARGV.add(ARGC + 1);
    let mut e = ENVP;
    while !(*e).is_null() {
        e = e.add(1);
    }
    AUXV = e.add(1) as *const u64;

    let at_phdr = auxv_get(3);
    let at_phent = auxv_get(4) as usize;
    let at_phnum = auxv_get(5) as usize;
    let at_base = auxv_get(7);
    let at_entry = auxv_get(9);

    init_tls_area();

    // ---- main executable module (already mapped by the kernel) ----
    let main_phdr = at_phdr as *const u8;
    let mut main_bias = 0u64;
    let mut i = 0usize;
    while i < at_phnum {
        let ph = main_phdr.add(i * at_phent);
        if u32_at(ph, 0) == PT_PHDR {
            let p_vaddr = u64_at(ph, 16);
            main_bias = at_phdr.wrapping_sub(p_vaddr);
            break;
        }
        i += 1;
    }
    let mm = arena_zero(core::mem::size_of::<Module>()) as *mut Module;
    (*mm).is_main = true;
    (*mm).global = true;
    (*mm).refcount = 1;
    (*mm).load_bias = main_bias;
    let mut exe_buf = [0u8; 256];
    let exe_path = b"/proc/self/exe\0";
    let rl = sc3(SYS_READLINK, exe_path.as_ptr() as usize, exe_buf.as_mut_ptr() as usize, 255);
    if rl > 0 {
        exe_buf[rl as usize] = 0;
        (*mm).path = arena_str(exe_buf.as_ptr());
    } else {
        (*mm).path = arena_str(b"main\0".as_ptr());
    }
    let at_execfn = auxv_get(31);
    if at_execfn != 0 {
        (*mm).name = arena_str(module_basename(at_execfn as *const u8));
    } else {
        (*mm).name = arena_str(module_basename((*mm).path));
    }
    if at_phdr != 0 && at_phent >= 56 {
        fill_from_phdrs(mm, main_phdr, at_phnum, at_phent, main_bias);
    }
    parse_dynamic(mm);
    // Determine entry point: ELF header e_entry + bias (fallback AT_ENTRY).
    let mut entry = at_entry;
    let hdr = main_bias as *const u8;
    if !hdr.is_null() && *hdr == 0x7f && *hdr.add(1) == b'E' {
        entry = main_bias.wrapping_add(u64_at(hdr, 24));
    }
    alloc_module_tls(mm);
    append_module(mm);

    // ---- load DT_NEEDED dependencies of main ----
    load_dependencies(mm);

    // ---- register ld.so itself in the global scope ----
    let ldmod = arena_zero(core::mem::size_of::<Module>()) as *mut Module;
    (*ldmod).is_ldso = true;
    (*ldmod).global = true;
    (*ldmod).refcount = 1;
    (*ldmod).load_bias = at_base;
    (*ldmod).path = arena_str(b"/lib/ld-airlibc.so\0".as_ptr());
    (*ldmod).name = arena_str(b"ld-airlibc.so\0".as_ptr());
    if at_base != 0 {
        let lh = at_base as *const u8;
        let phoff = u64_at(lh, 0x20) as usize;
        let phent = u16_at(lh, 0x36) as usize;
        let phnum = u16_at(lh, 0x38) as usize;
        let ph = lh.add(phoff);
        fill_from_phdrs(ldmod, ph, phnum, phent, at_base);
        parse_dynamic(ldmod);
    }
    append_module(ldmod);

    // ---- relocate all startup modules (libraries first, main last) ----
    let startup_count = MOD_COUNT;
    // Make library code executable before IFUNC resolvers run.
    i = 0;
    while i < startup_count {
        let m = ALL_MODS[i];
        if !(*m).is_main && !(*m).is_ldso {
            protect_segments(m, false);
        }
        i += 1;
    }
    let mut kk = startup_count;
    while kk > 0 {
        kk -= 1;
        let m = ALL_MODS[kk];
        if !(*m).is_ldso {
            relocate_phase(m, 0);
        }
    }
    kk = startup_count;
    while kk > 0 {
        kk -= 1;
        let m = ALL_MODS[kk];
        if !(*m).is_ldso {
            relocate_phase(m, 1);
        }
    }
    // RELRO + TLS images
    i = 0;
    while i < startup_count {
        let m = ALL_MODS[i];
        if !(*m).is_main && !(*m).is_ldso {
            protect_segments(m, true);
        }
        if !(*m).is_ldso {
            copy_module_tls(m);
        }
        i += 1;
    }
    setup_thread_pointer();

    // ---- tell libairlibc.so to route dlopen/dlsym/dlclose/dlerror to us ----
    let hooks_name = b"__airlibc_set_dl_hooks\0";
    let hook = lookup_global(hooks_name.as_ptr(), core::ptr::null());
    if hook.found && hook.addr != 0 {
        type SetHooks = unsafe extern "C" fn(
            unsafe extern "C" fn(*const u8, i32) -> *mut u8,
            unsafe extern "C" fn(*mut u8, *const u8) -> *mut u8,
            unsafe extern "C" fn(*mut u8) -> i32,
            unsafe extern "C" fn() -> *mut u8,
            unsafe extern "C" fn(*const TlsIndex) -> *mut u8,
        );
        let set: SetHooks = core::mem::transmute(hook.addr as usize);
        set(__air_rtld_dlopen, __air_rtld_dlsym, __air_rtld_dlclose, __air_rtld_dlerror, __tls_get_addr);
    }

    // ---- register destructors with the C runtime's atexit ----
    let atexit_name = b"atexit\0";
    let at = lookup_global(atexit_name.as_ptr(), core::ptr::null());
    if at.found && at.addr != 0 {
        type AtexitFn = unsafe extern "C" fn(Option<extern "C" fn()>) -> i32;
        let reg: AtexitFn = core::mem::transmute(at.addr as usize);
        let _ = reg(Some(__air_rtld_fini));
    }

    // ---- run constructors: preinit (main), then deps, then main ----
    run_array((*mm).preinit_array, (*mm).preinit_arraysz, false);
    let mut k = startup_count;
    while k > 0 {
        k -= 1;
        let m = ALL_MODS[k];
        if !(*m).is_ldso {
            run_module_init(m, false);
        }
    }

    // ---- jump to the main executable entry point with the original stack ----
    air_jump_entry(MAIN_SP, entry as usize)
}
