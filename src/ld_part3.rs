unsafe fn append_module(m: *mut Module) {
    if MOD_COUNT >= MAX_MODS {
        fatal(b"too many shared objects");
    }
    ALL_MODS[MOD_COUNT] = m;
    MOD_COUNT += 1;
}

unsafe fn module_basename(path: *const u8) -> *const u8 {
    let mut last = path;
    let mut i = 0usize;
    while *path.add(i) != 0 {
        if *path.add(i) == b'/' {
            last = path.add(i + 1);
        }
        i += 1;
    }
    last
}

unsafe fn find_loaded_by_name(name: *const u8) -> *mut Module {
    let base = module_basename(name);
    let mut i = 0usize;
    while i < MOD_COUNT {
        let m = ALL_MODS[i];
        if !m.is_null() && !(*m).closed {
            if !(*m).name.is_null() {
                if cstr_eq((*m).name, name) || cstr_eq(module_basename((*m).name), base) {
                    return m;
                }
            }
            if !(*m).path.is_null() {
                if cstr_eq(module_basename((*m).path), base) {
                    return m;
                }
            }
        }
        i += 1;
    }
    core::ptr::null_mut()
}

unsafe fn path_join_dir(dir: *const u8, name: *const u8) -> *mut u8 {
    let ld = slen(dir);
    let ln = slen(name);
    let need_slash = ld > 0 && *dir.add(ld - 1) != b'/';
    let p = arena_alloc(ld + ln + 2);
    memcpy(p, dir, ld);
    let mut o = ld;
    if need_slash {
        *p.add(o) = b'/';
        o += 1;
    }
    memcpy(p.add(o), name, ln + 1);
    p
}

unsafe fn expand_origin(path: *const u8, origin: *const u8) -> *mut u8 {
    if !cstr_starts(path, b"$ORIGIN") && !cstr_starts(path, b"${ORIGIN}") {
        return arena_str(path);
    }
    let pre_len = if cstr_starts(path, b"${ORIGIN}") { 9 } else { 7 };
    let rest = path.add(pre_len);
    let lo = slen(origin);
    let lr = slen(rest);
    let p = arena_alloc(lo + lr + 1);
    memcpy(p, origin, lo);
    memcpy(p.add(lo), rest, lr + 1);
    p
}

unsafe fn dirname_copy(path: *const u8) -> *mut u8 {
    let n = slen(path);
    let mut last = usize::MAX;
    let mut i = 0usize;
    while i < n {
        if *path.add(i) == b'/' {
            last = i;
        }
        i += 1;
    }
    if last == usize::MAX {
        let p = arena_alloc(2);
        *p = b'.';
        *p.add(1) = 0;
        return p;
    }
    let mut end = last;
    if end == 0 {
        end = 1;
    }
    let p = arena_alloc(end + 1);
    memcpy(p, path, end);
    *p.add(end) = 0;
    p
}

unsafe fn try_search_dirs(dirs: *const u8, name: *const u8, origin: *const u8) -> *mut u8 {
    if dirs.is_null() {
        return core::ptr::null_mut();
    }
    let mut p = dirs;
    loop {
        let mut len = 0usize;
        while *p.add(len) != 0 && *p.add(len) != b':' {
            len += 1;
        }
        if len > 0 {
            let dir = arena_alloc(len + 1);
            memcpy(dir, p, len);
            *dir.add(len) = 0;
            let exp = expand_origin(dir, origin);
            let cand = path_join_dir(exp, name);
            let mut sz = 0usize;
            let buf = read_file(cand, &mut sz);
            if !buf.is_null() {
                sys_munmap(buf as usize, sz);
                return cand;
            }
        } else {
            let cand = arena_str(name);
            let mut sz = 0usize;
            let buf = read_file(cand, &mut sz);
            if !buf.is_null() {
                sys_munmap(buf as usize, sz);
                return cand;
            }
        }
        if *p.add(len) == 0 {
            break;
        }
        p = p.add(len + 1);
    }
    core::ptr::null_mut()
}

unsafe fn find_env(name: &[u8]) -> *const u8 {
    let mut i = 0usize;
    while i < 256 {
        let e = *ENVP.add(i);
        if e.is_null() {
            break;
        }
        let mut ok = true;
        let mut j = 0usize;
        while j < name.len() {
            if *e.add(j) != name[j] {
                ok = false;
                break;
            }
            j += 1;
        }
        if ok && *e.add(name.len()) == b'=' {
            return e.add(name.len() + 1);
        }
        i += 1;
    }
    core::ptr::null()
}

unsafe fn file_exists(path: *const u8) -> bool {
    let mut sz = 0usize;
    let b = read_file(path, &mut sz);
    if b.is_null() {
        return false;
    }
    sys_munmap(b as usize, sz);
    true
}

unsafe fn search_library(requester: *mut Module, name: *const u8) -> *mut u8 {
    if slen(name) == 0 {
        return core::ptr::null_mut();
    }
    if cstr_starts(name, b"/") || cstr_starts(name, b"./") || cstr_starts(name, b"../") {
        let p = arena_str(name);
        if file_exists(p) {
            return p;
        }
        return core::ptr::null_mut();
    }
    let origin = if requester.is_null() || (*requester).path.is_null() {
        arena_str(b"/usr/lib/airlibc\0".as_ptr())
    } else {
        dirname_copy((*requester).path)
    };
    // LD_LIBRARY_PATH
    let lp = find_env(b"LD_LIBRARY_PATH");
    if !lp.is_null() {
        let p = try_search_dirs(lp, name, origin);
        if !p.is_null() {
            return p;
        }
    }
    // requester RUNPATH then RPATH
    if !requester.is_null() && !(*requester).runpath.is_null() {
        let p = try_search_dirs((*requester).runpath, name, origin);
        if !p.is_null() {
            return p;
        }
    }
    if !requester.is_null() && !(*requester).rpath.is_null() {
        let p = try_search_dirs((*requester).rpath, name, origin);
        if !p.is_null() {
            return p;
        }
    }
    // default system paths
    let mut dirs = [b"/usr/lib/airlibc\0".as_slice(), b"/lib\0".as_slice(), b"/usr/lib\0".as_slice(), b"/lib/airlibc\0".as_slice()];
    for d in dirs.iter_mut() {
        let cand = path_join_dir(d.as_ptr(), name);
        if file_exists(cand) {
            return cand;
        }
    }
    core::ptr::null_mut()
}

unsafe fn load_object_path(path: *const u8, requested_name: *const u8) -> *mut Module {
    let mut size = 0usize;
    let data = read_file(path, &mut size);
    if data.is_null() {
        fatal_cstr(b"cannot open ", path);
    }
    if size < 64 || *data != 0x7f || *data.add(1) != b'E' || *data.add(2) != b'L' || *data.add(3) != b'F' {
        fatal_cstr(b"not an ELF file: ", path);
    }
    if *data.add(4) != 2 {
        fatal_cstr(b"not a 64-bit ELF file: ", path);
    }
    let e_type = u16_at(data, 16);
    let e_machine = u16_at(data, 18);
    let e_entry = u64_at(data, 24);
    let e_phoff = u64_at(data, 0x20) as usize;
    let e_phentsize = u16_at(data, 0x36) as usize;
    let e_phnum = u16_at(data, 0x38) as usize;
    if e_machine != 62 || e_phentsize < 56 || e_phoff + e_phnum * e_phentsize > size {
        fatal_cstr(b"bad ELF header: ", path);
    }
    if e_type != 3 && e_type != 2 {
        fatal_cstr(b"not a shared object: ", path);
    }
    let mut min_vaddr = u64::MAX;
    let mut max_vaddr = 0u64;
    let mut i = 0usize;
    while i < e_phnum {
        let ph = data.add(e_phoff + i * e_phentsize);
        if u32_at(ph, 0) == PT_LOAD {
            let v = u64_at(ph, 16);
            let msz = u64_at(ph, 40);
            if v < min_vaddr {
                min_vaddr = v;
            }
            if v + msz > max_vaddr {
                max_vaddr = v + msz;
            }
        }
        i += 1;
    }
    if min_vaddr == u64::MAX || max_vaddr <= min_vaddr {
        fatal_cstr(b"no loadable segments: ", path);
    }
    let page_min = (min_vaddr & !0xfff) as usize;
    let span = (((max_vaddr as usize) - page_min) + 0xfff) & !0xfff;
    let want_fixed = e_type == 2;
    let map_addr: *mut u8;
    let bias: u64;
    if want_fixed {
        map_addr = sys_mmap_fixed(page_min, span, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED);
        if map_addr.is_null() {
            fatal_cstr(b"mmap fixed failed: ", path);
        }
        bias = 0;
    } else {
        map_addr = sys_mmap(span, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS);
        if map_addr.is_null() {
            fatal_cstr(b"mmap failed: ", path);
        }
        bias = map_addr as u64 - page_min as u64;
    }
    i = 0;
    while i < e_phnum {
        let ph = data.add(e_phoff + i * e_phentsize);
        if u32_at(ph, 0) == PT_LOAD {
            let p_offset = u64_at(ph, 8) as usize;
            let p_vaddr = u64_at(ph, 16);
            let p_filesz = u64_at(ph, 32) as usize;
            let p_memsz = u64_at(ph, 40) as usize;
            if p_offset + p_filesz > size {
                fatal_cstr(b"segment outside file: ", path);
            }
            let dst = (bias + p_vaddr) as *mut u8;
            if p_filesz > 0 {
                memcpy(dst, data.add(p_offset), p_filesz);
            }
            if p_memsz > p_filesz {
                memset(dst.add(p_filesz), 0, p_memsz - p_filesz);
            }
        }
        i += 1;
    }
    let m = arena_zero(core::mem::size_of::<Module>()) as *mut Module;
    (*m).path = arena_str(path);
    (*m).name = if requested_name.is_null() { arena_str(module_basename(path)) } else { arena_str(requested_name) };
    (*m).load_bias = bias;
    (*m).map_base = map_addr as u64;
    (*m).map_size = span;
    (*m).global = true;
    (*m).refcount = 1;
    fill_from_phdrs(m, data.add(e_phoff), e_phnum, e_phentsize, bias);
    let _ = e_entry;
    parse_dynamic(m);
    if !(*m).name.is_null() && (*m).soname.is_null() {
        // keep requested name
    }
    alloc_module_tls(m);
    append_module(m);
    sys_munmap(data as usize, size);
    m
}

unsafe fn load_dependencies(m: *mut Module) {
    let mut offsets = [0u64; 64];
    let mut n = 0usize;
    if !(*m).dynamic.is_null() && !(*m).dynstr.is_null() {
        let mut p = (*m).dynamic;
        loop {
            let tag = *p;
            let val = *p.add(1);
            if tag == DT_NULL {
                break;
            }
            if tag == DT_NEEDED && n < offsets.len() {
                offsets[n] = val;
                n += 1;
            }
            p = p.add(2);
        }
    }
    let mut i = 0usize;
    while i < n {
        let name = (*m).dynstr.add(offsets[i] as usize);
        if find_loaded_by_name(name).is_null() {
            let path = search_library(m, name);
            if path.is_null() {
                wr_str(2, b"ld-airlibc.so: cannot find library: ");
                wr_cstr(2, name);
                wr_str(2, b"\n");
                sys_exit(127);
            }
            let child = load_object_path(path, name);
            load_dependencies(child);
        }
        i += 1;
    }
}

// ---------------------------------------------------------------------------
// Relocations.
// ---------------------------------------------------------------------------
unsafe fn apply_one_irelative(m: *mut Module, loc: *mut u8, addend: i64) {
    let faddr = ((*m).load_bias.wrapping_add(addend as u64)) as usize;
    let f: extern "C" fn() -> u64 = core::mem::transmute(faddr);
    let v = f();
    put_u64(loc, v);
}

