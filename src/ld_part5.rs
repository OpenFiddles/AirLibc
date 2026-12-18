#[no_mangle]
pub extern "C" fn __air_rtld_fini() {
    unsafe {
        let mut i = 0usize;
        while i < MOD_COUNT {
            let m = ALL_MODS[i];
            if !m.is_null() {
                run_module_fini(m);
            }
            i += 1;
        }
    }
}

// ---------------------------------------------------------------------------
// dlopen / dlsym / dlclose / dlerror / __tls_get_addr
// ---------------------------------------------------------------------------
const RTLD_LAZY: i32 = 0x00001;
const RTLD_NOW: i32 = 0x00002;
const RTLD_GLOBAL: i32 = 0x00100;
const RTLD_DEFAULT: *mut u8 = core::ptr::null_mut();
const RTLD_NEXT: *mut u8 = usize::MAX as *mut u8;

unsafe fn relocate_and_init_new(old_count: usize) {
    // Make newly mapped code executable before relocations/IFUNC resolvers.
    let mut i = old_count;
    while i < MOD_COUNT {
        let m = ALL_MODS[i];
        if !(*m).is_main && !(*m).is_ldso {
            protect_segments(m, false);
        }
        i += 1;
    }
    i = old_count;
    while i < MOD_COUNT {
        relocate_phase(ALL_MODS[i], 0);
        i += 1;
    }
    i = old_count;
    while i < MOD_COUNT {
        relocate_phase(ALL_MODS[i], 1);
        i += 1;
    }
    i = old_count;
    while i < MOD_COUNT {
        let m = ALL_MODS[i];
        if !(*m).is_main && !(*m).is_ldso {
            protect_segments(m, true);
        }
        copy_module_tls(m);
        i += 1;
    }
    // reverse order so dependencies initialise before dependents
    let mut k = MOD_COUNT;
    while k > old_count {
        k -= 1;
        let m = ALL_MODS[k];
        if !(*m).is_ldso {
            run_module_init(m, false);
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn __air_rtld_dlopen(path: *const u8, flags: i32) -> *mut u8 {
    if path.is_null() {
        if MOD_COUNT > 0 {
            return ALL_MODS[0] as *mut u8;
        }
        return core::ptr::null_mut();
    }
    let existing = find_loaded_by_name(path);
    if !existing.is_null() && !(*existing).closed {
        (*existing).refcount += 1;
        if flags & RTLD_GLOBAL != 0 {
            (*existing).global = true;
        }
        return existing as *mut u8;
    }
    let resolved = search_library(core::ptr::null_mut(), path);
    if resolved.is_null() {
        set_error_cstr(b"cannot open shared object: ", path);
        return core::ptr::null_mut();
    }
    let old_count = MOD_COUNT;
    let m = load_object_path(resolved, path);
    // make the new group visible while relocating it
    (*m).global = true;
    load_dependencies(m);
    // new dependencies were appended globally; force them visible for self-resolution
    let mut i = old_count;
    while i < MOD_COUNT {
        (*ALL_MODS[i]).global = true;
        i += 1;
    }
    relocate_and_init_new(old_count);
    if flags & RTLD_GLOBAL == 0 {
        let mut j = old_count;
        while j < MOD_COUNT {
            (*ALL_MODS[j]).global = false;
            j += 1;
        }
    }
    let _ = (RTLD_LAZY, RTLD_NOW);
    m as *mut u8
}

#[no_mangle]
pub unsafe extern "C" fn __air_rtld_dlsym(handle: *mut u8, symbol: *const u8) -> *mut u8 {
    if symbol.is_null() {
        return core::ptr::null_mut();
    }
    if handle.is_null() || handle == RTLD_NEXT {
        let r = lookup_global(symbol, core::ptr::null());
        if r.found {
            return r.addr as *mut u8;
        }
        set_error(b"symbol not found");
        return core::ptr::null_mut();
    }
    let m = handle as *mut Module;
    let mut r = Resolution::none();
    if !m.is_null() {
        r = lookup_in_module(m, symbol, core::ptr::null());
    }
    if !r.found {
        r = lookup_global(symbol, core::ptr::null());
    }
    if r.found {
        return r.addr as *mut u8;
    }
    let _ = RTLD_DEFAULT;
    set_error(b"symbol not found");
    core::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn __air_rtld_dlclose(handle: *mut u8) -> i32 {
    if handle.is_null() || handle == RTLD_DEFAULT || handle == RTLD_NEXT {
        return 0;
    }
    let m = handle as *mut Module;
    if m.is_null() {
        return -1;
    }
    (*m).refcount -= 1;
    if (*m).refcount <= 0 {
        run_module_fini(m);
        (*m).global = false;
        (*m).closed = true;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn __air_rtld_dlerror() -> *mut u8 {
    if DL_ERR[0] == 0 {
        return core::ptr::null_mut();
    }
    let n = slen(DL_ERR.as_ptr());
    memcpy(DL_ERR_OUT.as_mut_ptr(), DL_ERR.as_ptr(), n + 1);
    DL_ERR[0] = 0;
    DL_ERR_OUT.as_mut_ptr()
}

#[repr(C)]
struct TlsIndex {
    ti_module: u64,
    ti_offset: u64,
}

#[no_mangle]
pub unsafe extern "C" fn __tls_get_addr(ti: *const TlsIndex) -> *mut u8 {
    if ti.is_null() {
        return core::ptr::null_mut();
    }
    let modid = (*ti).ti_module;
    let off = (*ti).ti_offset;
    let mut i = 0usize;
    while i < MOD_COUNT {
        let m = ALL_MODS[i];
        if !m.is_null() && (*m).has_tls && (*m).tls_modid == modid {
            return ((*m).tls_block.wrapping_add(off)) as *mut u8;
        }
        i += 1;
    }
    core::ptr::null_mut()
}

// ---------------------------------------------------------------------------
// Entry point called from the assembly bootstrap.
// ---------------------------------------------------------------------------
