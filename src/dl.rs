//! dlopen / dlsym / dlclose / dlerror: an in-process ELF64 dynamic loader.
//!
//! It maps shared objects into memory, applies x86_64 relocations, binds
//! symbols against already loaded objects and the main executable, and runs
//! DT_INIT / DT_INIT_ARRAY. Unloading (dlclose) drops the module from the
//! symbol scope; mapped pages stay resident (no unmapping while pointers may
//! live), which is safe and documented.

use crate::errno::*;
use crate::malloc::{calloc, free, malloc};
use crate::string::{memcmp, memcpy, memset, strlen};
use crate::sys;

pub const RTLD_LAZY: i32 = 0x00001;
pub const RTLD_NOW: i32 = 0x00002;
pub const RTLD_LOCAL: i32 = 0;
pub const RTLD_GLOBAL: i32 = 0x00100;
pub const RTLD_DEFAULT: *mut u8 = core::ptr::null_mut();
pub const RTLD_NEXT: *mut u8 = usize::MAX as *mut u8;

#[derive(Clone, Copy)]
struct Section {
    name_off: u32,
    stype: u32,
    addr: u64,
    offset: u64,
    size: u64,
    link: u32,
    entsize: u64,
}

pub struct Module {
    pub base: u64,
    pub size: usize,
    pub path: [u8; 256],
    pub dynsym: u64,
    pub dynstr: u64,
    pub syment: u64,
    pub nsyms: usize,
    pub symtab: u64,
    pub strtab: u64,
    pub nsyms_all: usize,
    pub load_bias: u64,
    pub global: i32,
    pub next: *mut Module,
}

static mut MODULES: *mut Module = core::ptr::null_mut();
static mut DL_ERR: [u8; 256] = [0; 256];
static mut MAIN_LOADED: bool = false;
static mut MAIN_MOD: *mut Module = core::ptr::null_mut();

// Hook table installed by ld-airlibc.so when this library runs dynamically.
// In static binaries there are no hooks and the built-in loader below is used.
type OpenFn = unsafe extern "C" fn(*const u8, i32) -> *mut u8;
type SymFn = unsafe extern "C" fn(*mut u8, *const u8) -> *mut u8;
type CloseFn = unsafe extern "C" fn(*mut u8) -> i32;
type ErrorFn = unsafe extern "C" fn() -> *mut u8;
type TlsFn = unsafe extern "C" fn(*const TlsIndex) -> *mut u8;
static mut HOOK_OPEN: Option<OpenFn> = None;
static mut HOOK_SYM: Option<SymFn> = None;
static mut HOOK_CLOSE: Option<CloseFn> = None;
static mut HOOK_ERROR: Option<ErrorFn> = None;
static mut HOOK_TLS: Option<TlsFn> = None;

#[repr(C)]
pub struct TlsIndex {
    pub ti_module: u64,
    pub ti_offset: u64,
}

#[no_mangle]
pub unsafe extern "C" fn __tls_get_addr(ti: *const TlsIndex) -> *mut u8 {
    if let Some(f) = HOOK_TLS {
        return f(ti);
    }
    core::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn __airlibc_set_dl_hooks(
    open: OpenFn,
    sym: SymFn,
    close: CloseFn,
    error: ErrorFn,
    tls: TlsFn,
) {
    HOOK_OPEN = Some(open);
    HOOK_SYM = Some(sym);
    HOOK_CLOSE = Some(close);
    HOOK_ERROR = Some(error);
    HOOK_TLS = Some(tls);
}

unsafe fn set_error(msg: &[u8]) {
    let n = if msg.len() > 255 { 255 } else { msg.len() };
    memcpy(DL_ERR.as_mut_ptr(), msg.as_ptr(), n);
    DL_ERR[n] = 0;
}

unsafe fn cstr_eq(a: *const u8, b: *const u8) -> bool {
    let mut i = 0;
    loop {
        let x = *a.add(i);
        let y = *b.add(i);
        if x != y {
            return false;
        }
        if x == 0 {
            return true;
        }
        i += 1;
    }
}

unsafe fn read_file(path: *const u8, size_out: *mut usize) -> *mut u8 {
    let fd = sys::open(path, sys::O_RDONLY, 0);
    if fd < 0 {
        return core::ptr::null_mut();
    }
    let mut st = sys::Stat::zero();
    if sys::fstat(fd, &mut st) < 0 || st.st_size <= 0 {
        sys::close(fd);
        return core::ptr::null_mut();
    }
    let size = st.st_size as usize;
    let buf = malloc(size);
    if buf.is_null() {
        sys::close(fd);
        return core::ptr::null_mut();
    }
    let mut off = 0usize;
    while off < size {
        let r = sys::read(fd, buf.add(off), size - off);
        if r <= 0 {
            break;
        }
        off += r as usize;
    }
    sys::close(fd);
    if off != size {
        free(buf);
        return core::ptr::null_mut();
    }
    *size_out = size;
    buf
}

unsafe fn u16_at(p: *const u8, off: usize) -> u16 {
    let mut v = [0u8; 2];
    memcpy(v.as_mut_ptr(), p.add(off), 2);
    u16::from_le_bytes(v)
}
unsafe fn u32_at(p: *const u8, off: usize) -> u32 {
    let mut v = [0u8; 4];
    memcpy(v.as_mut_ptr(), p.add(off), 4);
    u32::from_le_bytes(v)
}
unsafe fn u64_at(p: *const u8, off: usize) -> u64 {
    let mut v = [0u8; 8];
    memcpy(v.as_mut_ptr(), p.add(off), 8);
    u64::from_le_bytes(v)
}
unsafe fn i64_at(p: *const u8, off: usize) -> i64 {
    u64_at(p, off) as i64
}

struct ElfSections {
    sections: *mut Section,
    count: usize,
    shstr: *const u8,
}

unsafe fn read_sections(data: *const u8, size: usize) -> ElfSections {
    let shoff = u64_at(data, 0x28) as usize;
    let shentsize = u16_at(data, 0x3a) as usize;
    let shnum = u16_at(data, 0x3c) as usize;
    let shstrndx = u16_at(data, 0x3e) as usize;
    let mut out = ElfSections {
        sections: core::ptr::null_mut(),
        count: 0,
        shstr: core::ptr::null(),
    };
    if shoff == 0 || shnum == 0 || shentsize < 64 || shoff + shnum * shentsize > size {
        return out;
    }
    let secs = calloc(shnum, core::mem::size_of::<Section>()) as *mut Section;
    if secs.is_null() {
        return out;
    }
    for i in 0..shnum {
        let b = data.add(shoff + i * shentsize);
        (*secs.add(i)) = Section {
            name_off: u32_at(b, 0),
            stype: u32_at(b, 4),
            addr: u64_at(b, 16),
            offset: u64_at(b, 24),
            size: u64_at(b, 32),
            link: u32_at(b, 40),
            entsize: u64_at(b, 56),
        };
    }
    if shstrndx < shnum {
        let s = &*secs.add(shstrndx);
        if s.offset as usize + s.size as usize <= size {
            out.shstr = data.add(s.offset as usize);
        }
    }
    out.sections = secs;
    out.count = shnum;
    out
}

unsafe fn str_at(base: *const u8, max: usize, off: usize) -> *const u8 {
    if off >= max || base.is_null() {
        return core::ptr::null();
    }
    base.add(off)
}

pub unsafe fn __air_dl_init() {
    // When a dynamic linker is running the process, it owns the global
    // module scope; do not parse the main executable separately.
    if HOOK_OPEN.is_some() {
        return;
    }
    // Load the main executable's symbol tables once, so shared objects can
    // resolve against the program that dlopen'd them.
    if MAIN_LOADED {
        return;
    }
    MAIN_LOADED = true;
    let mut size = 0usize;
    let path = b"/proc/self/exe\0".as_ptr();
    let data = read_file(path, &mut size);
    if data.is_null() {
        return;
    }
    let m = calloc(1, core::mem::size_of::<Module>()) as *mut Module;
    if m.is_null() {
        free(data);
        return;
    }
    (*m).base = 0;
    (*m).load_bias = 0;
    (*m).global = 1;
    let secs = read_sections(data, size);
    if !secs.sections.is_null() {
        for i in 0..secs.count {
            let s = &*secs.sections.add(i);
            if s.stype == 2 || s.stype == 11 {
                // SYMTAB (2) or DYNSYM (11)
                let name = if secs.shstr.is_null() {
                    core::ptr::slice_from_raw_parts(core::ptr::null::<u8>(), 0) as *const u8
                } else {
                    secs.shstr.add(s.name_off as usize)
                };
                let is_dyn = name != core::ptr::null() && cstr_eq(name, b".dynsym\0".as_ptr());
                let strsec = if (s.link as usize) < secs.count {
                    &*secs.sections.add(s.link as usize)
                } else {
                    continue;
                };
                if s.offset as usize + s.size as usize > size || strsec.offset as usize + strsec.size as usize > size {
                    continue;
                }
                let entsize = if s.entsize >= 24 { s.entsize as usize } else { 24 };
                let nsyms = s.size as usize / entsize;
                if is_dyn {
                    (*m).dynsym = data.add(s.offset as usize) as u64;
                    (*m).dynstr = data.add(strsec.offset as usize) as u64;
                    (*m).syment = entsize as u64;
                    (*m).nsyms = nsyms;
                } else {
                    (*m).symtab = data.add(s.offset as usize) as u64;
                    (*m).strtab = data.add(strsec.offset as usize) as u64;
                    (*m).nsyms_all = nsyms;
                }
            }
        }
        free(secs.sections as *mut u8);
        // Keep the file image alive: the symbols point into it.
        MAIN_MOD = m;
        (*m).next = MODULES;
        MODULES = m;
    }
}

struct SymLookup {
    addr: u64,
    found: bool,
}

unsafe fn lookup_in_symtab(
    symtab: u64,
    strtab: u64,
    nsyms: usize,
    entsize: usize,
    name: *const u8,
    bias: u64,
) -> SymLookup {
    let mut out = SymLookup { addr: 0, found: false };
    if symtab == 0 || strtab == 0 || nsyms == 0 {
        return out;
    }
    let base = symtab as *const u8;
    let strbase = strtab as *const u8;
    let mut i = 1usize;
    while i < nsyms {
        let e = base.add(i * entsize);
        let st_name = u32_at(e, 0);
        let st_info = *e.add(4);
        let st_shndx = u16_at(e, 6);
        let st_value = u64_at(e, 8);
        // bind = st_info >> 4 (1=GLOBAL, 2=WEAK)
        let bind = st_info >> 4;
        if st_name != 0 && st_shndx != 0 && (bind == 1 || bind == 2) {
            let sname = strbase.add(st_name as usize);
            if cstr_eq(sname, name) {
                let addr = if st_value != 0 { bias.wrapping_add(st_value) } else { 0 };
                if addr != 0 {
                    out.addr = addr;
                    out.found = true;
                    if bind == 1 {
                        return out;
                    }
                }
            }
        }
        i += 1;
    }
    out
}

unsafe fn lookup_module(m: *mut Module, name: *const u8) -> SymLookup {
    let mut r = lookup_in_symtab((*m).dynsym, (*m).dynstr, (*m).nsyms, (*m).syment as usize, name, (*m).load_bias);
    if !r.found && (*m).symtab != 0 {
        r = lookup_in_symtab((*m).symtab, (*m).strtab, (*m).nsyms_all, 24, name, (*m).load_bias);
    }
    r
}

unsafe fn resolve_symbol(name: *const u8, skip: *mut Module) -> u64 {
    let mut m = MODULES;
    while !m.is_null() {
        if m != skip {
            // shared objects take precedence; main executable last
            let r = lookup_module(m, name);
            if r.found {
                return r.addr;
            }
        }
        m = (*m).next;
    }
    0
}

unsafe fn resolve_symbol_any(name: *const u8) -> u64 {
    let mut m = MODULES;
    while !m.is_null() {
        let r = lookup_module(m, name);
        if r.found {
            return r.addr;
        }
        m = (*m).next;
    }
    0
}

pub unsafe fn __air_dlopen(path: *const u8, flags: i32) -> *mut u8 {
    __air_dl_init();
    if path.is_null() {
        return MAIN_MOD as *mut u8;
    }
    let mut size = 0usize;
    let data = read_file(path, &mut size);
    if data.is_null() {
        set_error(b"cannot open shared object\0");
        return core::ptr::null_mut();
    }
    if size < 64 || *data != 0x7f || *data.add(1) != b'E' || *data.add(2) != b'L' || *data.add(3) != b'F' {
        free(data);
        set_error(b"not an ELF file\0");
        return core::ptr::null_mut();
    }
    if *data.add(4) != 2 {
        free(data);
        set_error(b"not a 64-bit ELF file\0");
        return core::ptr::null_mut();
    }
    let e_type = u16_at(data, 16);
    let e_phoff = u64_at(data, 0x20) as usize;
    let e_phentsize = u16_at(data, 0x36) as usize;
    let e_phnum = u16_at(data, 0x38) as usize;
    if e_phentsize < 56 || e_phoff + e_phnum * e_phentsize > size {
        free(data);
        set_error(b"bad program headers\0");
        return core::ptr::null_mut();
    }
    let is_dyn = e_type == 3;
    if e_type != 3 && e_type != 2 {
        free(data);
        set_error(b"not a shared object or executable\0");
        return core::ptr::null_mut();
    }
    // Find load span
    let mut min_vaddr = u64::MAX;
    let mut max_vaddr = 0u64;
    for i in 0..e_phnum {
        let ph = data.add(e_phoff + i * e_phentsize);
        let p_type = u32_at(ph, 0);
        if p_type == 1 {
            let p_vaddr = u64_at(ph, 16);
            let p_memsz = u64_at(ph, 40);
            if p_vaddr < min_vaddr {
                min_vaddr = p_vaddr;
            }
            if p_vaddr + p_memsz > max_vaddr {
                max_vaddr = p_vaddr + p_memsz;
            }
        }
    }
    if min_vaddr == u64::MAX || max_vaddr <= min_vaddr {
        free(data);
        set_error(b"no loadable segments\0");
        return core::ptr::null_mut();
    }
    let page_min = (min_vaddr & !0xfff) as usize;
    let span = ((max_vaddr as usize - page_min) + 0xfff) & !0xfff;
    let map_addr: *mut u8;
    let load_bias: u64;
    if is_dyn {
        let p = sys::mmap(
            core::ptr::null_mut(),
            span,
            sys::PROT_READ | sys::PROT_WRITE,
            sys::MAP_PRIVATE | sys::MAP_ANONYMOUS,
            -1,
            0,
        );
        if p == sys::MAP_FAILED {
            free(data);
            set_error(b"mmap failed\0");
            return core::ptr::null_mut();
        }
        map_addr = p;
        load_bias = p as u64 - page_min as u64;
    } else {
        let p = sys::mmap(
            page_min as *mut u8,
            span,
            sys::PROT_READ | sys::PROT_WRITE,
            sys::MAP_PRIVATE | sys::MAP_ANONYMOUS | sys::MAP_FIXED,
            -1,
            0,
        );
        if p == sys::MAP_FAILED {
            free(data);
            set_error(b"mmap fixed failed\0");
            return core::ptr::null_mut();
        }
        map_addr = p;
        load_bias = 0;
    }
    // Copy segments
    let mut dyn_ptr: *const u8 = core::ptr::null();
    let mut dyn_size = 0usize;
    for i in 0..e_phnum {
        let ph = data.add(e_phoff + i * e_phentsize);
        let p_type = u32_at(ph, 0);
        if p_type == 1 {
            let p_offset = u64_at(ph, 8) as usize;
            let p_vaddr = u64_at(ph, 16);
            let p_filesz = u64_at(ph, 32) as usize;
            let p_memsz = u64_at(ph, 40) as usize;
            let dst = (load_bias + p_vaddr) as *mut u8;
            if p_filesz > 0 {
                if p_offset + p_filesz > size {
                    free(data);
                    set_error(b"segment out of file\0");
                    return core::ptr::null_mut();
                }
                memcpy(dst, data.add(p_offset), p_filesz);
            }
            if p_memsz > p_filesz {
                memset(dst.add(p_filesz), 0, p_memsz - p_filesz);
            }
        } else if p_type == 2 {
            // PT_DYNAMIC
            let p_offset = u64_at(ph, 8) as usize;
            let p_vaddr = u64_at(ph, 16);
            let p_filesz = u64_at(ph, 32) as usize;
            let _ = p_offset;
            dyn_ptr = (load_bias + p_vaddr) as *const u8;
            dyn_size = p_filesz;
        }
    }
    let m = calloc(1, core::mem::size_of::<Module>()) as *mut Module;
    if m.is_null() {
        free(data);
        set_error(b"out of memory\0");
        return core::ptr::null_mut();
    }
    (*m).base = map_addr as u64;
    (*m).size = span;
    (*m).load_bias = load_bias;
    (*m).global = if flags & RTLD_GLOBAL != 0 { 1 } else { 0 };
    let mut plen = 0usize;
    while plen < 255 && *path.add(plen) != 0 {
        (*m).path[plen] = *path.add(plen);
        plen += 1;
    }
    // Section headers (already relocated in memory): parse from the original buffer
    let secs = read_sections(data, size);
    if !secs.sections.is_null() {
        for i in 0..secs.count {
            let s = &*secs.sections.add(i);
            if s.stype == 11 {
                let strsec = &*secs.sections.add(s.link as usize);
                (*m).dynsym = load_bias + s.addr;
                (*m).dynstr = load_bias + strsec.addr;
                (*m).syment = if s.entsize >= 24 { s.entsize } else { 24 };
                (*m).nsyms = (s.size / (*m).syment) as usize;
            } else if s.stype == 2 {
                let strsec = &*secs.sections.add(s.link as usize);
                (*m).symtab = load_bias + s.addr;
                (*m).strtab = load_bias + strsec.addr;
                (*m).nsyms_all = (s.size / 24) as usize;
            }
        }
        free(secs.sections as *mut u8);
    }
    // Register before relocating so inter-module symbols resolve.
    (*m).next = MODULES;
    MODULES = m;

    // Parse PT_DYNAMIC
    let mut rela_va = 0u64;
    let mut rela_sz = 0u64;
    let mut jmprel_va = 0u64;
    let mut jmprel_sz = 0u64;
    let mut init_va = 0u64;
    let mut init_array_va = 0u64;
    let mut init_array_sz = 0u64;
    if !dyn_ptr.is_null() {
        let n = dyn_size / 16;
        for i in 0..n {
            let e = dyn_ptr.add(i * 16);
            let tag = i64_at(e, 0);
            let val = u64_at(e, 8);
            match tag {
                0 => break,
                7 => rela_va = val,
                8 => rela_sz = val,
                23 => jmprel_va = val,
                2 => jmprel_sz = val,
                12 => init_va = val,
                25 => init_array_va = val,
                27 => init_array_sz = val,
                _ => {}
            }
        }
        // Relocate a single RELA table
        let mut do_table = |table_va: u64, table_sz: u64| {
            if table_va == 0 || table_sz == 0 {
                return;
            }
            let count = (table_sz / 24) as usize;
            let base = (load_bias + table_va) as *const u8;
            for k in 0..count {
                let r = base.add(k * 24);
                let r_offset = u64_at(r, 0);
                let r_info = u64_at(r, 8);
                let r_addend = i64_at(r, 16) as u64;
                let rtype = (r_info & 0xffffffff) as u32;
                let sym_idx = (r_info >> 32) as usize;
                let loc = (load_bias + r_offset) as *mut u64;
                let mut sym_val = 0u64;
                if sym_idx != 0 {
                    sym_val = resolve_sym_index(m, sym_idx).unwrap_or(0);
                }
                match rtype {
                    0 => {}
                    1 | 6 | 7 => {
                        // R_X86_64_64, GLOB_DAT, JUMP_SLOT
                        if sym_val == 0 && sym_idx != 0 {
                            // symbol not found: leave zero, report on first call
                            *loc = 0;
                            continue;
                        }
                        *loc = sym_val.wrapping_add(r_addend);
                    }
                    8 => {
                        // RELATIVE
                        *loc = load_bias.wrapping_add(r_addend);
                    }
                    5 => {
                        // COPY: copy from the defining object
                        let name = sym_name(m, sym_idx);
                        let nsym = sym_size(m, sym_idx) as usize;
                        if !name.is_null() && nsym > 0 {
                            let src = resolve_symbol_any(name) as *const u8;
                            if src as usize != 0 {
                                memcpy(loc as *mut u8, src, nsym);
                            }
                        }
                    }
                    37 => {
                        // IRELATIVE: resolver function address in addend
                        let f: extern "C" fn() -> u64 = core::mem::transmute((load_bias + r_addend) as usize);
                        *loc = f();
                    }
                    _ => {}
                }
            }
        };
        do_table(rela_va, rela_sz);
        do_table(jmprel_va, jmprel_sz);

        // mprotect segments to their final permissions
        for i in 0..e_phnum {
            let ph = data.add(e_phoff + i * e_phentsize);
            if u32_at(ph, 0) == 1 {
                let p_vaddr = u64_at(ph, 16);
                let p_memsz = u64_at(ph, 40);
                let p_flags = u32_at(ph, 4);
                let mut prot = 0;
                if p_flags & 4 != 0 {
                    prot |= sys::PROT_READ;
                }
                if p_flags & 2 != 0 {
                    prot |= sys::PROT_WRITE;
                }
                if p_flags & 1 != 0 {
                    prot |= sys::PROT_EXEC;
                }
                let start = ((load_bias + p_vaddr) & !0xfff) as *mut u8;
                let end = ((load_bias + p_vaddr + p_memsz + 0xfff) & !0xfff) as usize;
                let _ = sys::mprotect(start, end - start as usize, prot);
            }
        }
        // Run initialisers
        let mut run_init = |va: u64| {
            if va != 0 {
                let f: extern "C" fn() = core::mem::transmute((load_bias + va) as usize);
                f();
            }
        };
        run_init(init_va);
        if init_array_va != 0 && init_array_sz > 0 {
            let cnt = (init_array_sz / 8) as usize;
            let arr = (load_bias + init_array_va) as *const u64;
            for k in 0..cnt {
                let fptr = *arr.add(k);
                if fptr != 0 && fptr != u64::MAX {
                    let f: extern "C" fn() = core::mem::transmute(fptr as usize);
                    f();
                }
            }
        }
    }
    free(data);
    m as *mut u8
}

unsafe fn sym_name(m: *mut Module, idx: usize) -> *const u8 {
    if (*m).dynsym == 0 || (*m).dynstr == 0 || idx >= (*m).nsyms {
        return core::ptr::null();
    }
    let e = ((*m).dynsym as *const u8).add(idx * (*m).syment as usize);
    let off = u32_at(e, 0) as usize;
    ((*m).dynstr as *const u8).add(off)
}
unsafe fn sym_size(m: *mut Module, idx: usize) -> u64 {
    if (*m).dynsym == 0 || idx >= (*m).nsyms {
        return 0;
    }
    let e = ((*m).dynsym as *const u8).add(idx * (*m).syment as usize);
    u64_at(e, 16)
}

unsafe fn resolve_sym_index(m: *mut Module, idx: usize) -> Option<u64> {
    if (*m).dynsym == 0 || idx >= (*m).nsyms {
        return None;
    }
    let e = ((*m).dynsym as *const u8).add(idx * (*m).syment as usize);
    let st_name = u32_at(e, 0);
    let st_shndx = u16_at(e, 6);
    let st_value = u64_at(e, 8);
    let name = ((*m).dynstr as *const u8).add(st_name as usize);
    if st_shndx != 0 && *name == 0 {
        return Some((*m).load_bias.wrapping_add(st_value));
    }
    if st_shndx != 0 && st_value != 0 {
        // Defined in this object; still prefer an interposed global definition.
        let g = resolve_symbol(name, m);
        if g != 0 {
            return Some(g);
        }
        return Some((*m).load_bias.wrapping_add(st_value));
    }
    let r = resolve_symbol(name, m);
    if r != 0 {
        Some(r)
    } else {
        // weak undefined -> 0
        let st_info = *e.add(5);
        let bind = st_info >> 4;
        if bind == 2 {
            Some(0)
        } else {
            None
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn dlopen(filename: *const u8, flags: i32) -> *mut u8 {
    if let Some(f) = HOOK_OPEN {
        return f(filename, flags);
    }
    __air_dlopen(filename, flags)
}

#[no_mangle]
pub unsafe extern "C" fn dlsym(handle: *mut u8, symbol: *const u8) -> *mut u8 {
    if symbol.is_null() {
        return core::ptr::null_mut();
    }
    if let Some(f) = HOOK_SYM {
        return f(handle, symbol);
    }
    __air_dl_init();
    if handle.is_null() || handle == RTLD_NEXT {
        let r = resolve_symbol_any(symbol);
        if r == 0 {
            set_error(b"symbol not found\0");
            return core::ptr::null_mut();
        }
        return r as *mut u8;
    }
    let m = handle as *mut Module;
    let r = lookup_module(m, symbol);
    if r.found {
        return r.addr as *mut u8;
    }
    // A handle also searches its dependencies and the global scope.
    let g = resolve_symbol_any(symbol);
    if g != 0 {
        return g as *mut u8;
    }
    set_error(b"symbol not found\0");
    core::ptr::null_mut()
}

#[no_mangle]
pub unsafe extern "C" fn dlclose(handle: *mut u8) -> i32 {
    if let Some(f) = HOOK_CLOSE {
        return f(handle);
    }
    if handle.is_null() {
        return 0;
    }
    let target = handle as *mut Module;
    let mut pp: *mut *mut Module = &raw mut MODULES;
    while !(*pp).is_null() {
        if *pp == target {
            *pp = (*target).next;
            return 0;
        }
        pp = &mut (*(*pp)).next;
    }
    -1
}

#[no_mangle]
pub unsafe extern "C" fn dlerror() -> *mut u8 {
    if let Some(f) = HOOK_ERROR {
        return f();
    }
    if DL_ERR[0] == 0 {
        return core::ptr::null_mut();
    }
    static mut OUT: [u8; 256] = [0; 256];
    let n = strlen(DL_ERR.as_ptr());
    memcpy(OUT.as_mut_ptr(), DL_ERR.as_ptr(), n + 1);
    DL_ERR[0] = 0;
    (OUT.as_mut_ptr()).add(0)
}

#[no_mangle]
pub unsafe extern "C" fn dladdr(addr: *const u8, info: *mut u8) -> i32 {
    let _ = (addr, info);
    0
}

#[no_mangle]
pub unsafe extern "C" fn __libc_dlopen_mode(path: *const u8, flags: i32) -> *mut u8 {
    dlopen(path, flags)
}
#[no_mangle]
pub unsafe extern "C" fn __libc_dlsym(handle: *mut u8, symbol: *const u8) -> *mut u8 {
    dlsym(handle, symbol)
}
#[no_mangle]
pub unsafe extern "C" fn __libc_dlclose(handle: *mut u8) -> i32 {
    dlclose(handle)
}
