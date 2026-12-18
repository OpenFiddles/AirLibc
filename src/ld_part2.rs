struct Module {
    path: *mut u8,
    name: *mut u8,
    load_bias: u64,
    map_base: u64,
    map_size: usize,
    is_main: bool,
    is_ldso: bool,
    global: bool,
    closed: bool,
    fini_done: bool,
    refcount: i32,

    dynamic: *const u64,
    dynsym: *const Elf64Sym,
    dynstr: *const u8,
    nsyms: usize,
    syment: usize,
    hash: u64,
    gnu_hash: u64,
    versym: *const u16,
    verdef: u64,
    verdefnum: u64,
    verneed: u64,
    verneednum: u64,
    soname: *const u8,
    rpath: *const u8,
    runpath: *const u8,

    rela: u64,
    relasz: u64,
    relaent: u64,
    jmprel: u64,
    pltrelsz: u64,
    pltrel: u64,
    relr: u64,
    relrsz: u64,
    relrent: u64,

    init: u64,
    fini: u64,
    init_array: u64,
    init_arraysz: u64,
    fini_array: u64,
    fini_arraysz: u64,
    preinit_array: u64,
    preinit_arraysz: u64,

    has_tls: bool,
    tls_vaddr: u64,
    tls_filesz: u64,
    tls_memsz: u64,
    tls_align: u64,
    tls_modid: u64,
    tls_tpoff: i64,
    tls_block: u64,

    relro_vaddr: u64,
    relro_memsz: u64,
    nseg: usize,
    segs: [Seg; 16],
}

const MAX_MODS: usize = 256;
static mut ALL_MODS: [*mut Module; MAX_MODS] = [core::ptr::null_mut(); MAX_MODS];
static mut MOD_COUNT: usize = 0;

static mut ARGC: usize = 0;
static mut ARGV: *const *const u8 = core::ptr::null();
static mut ENVP: *const *const u8 = core::ptr::null();
static mut AUXV: *const u64 = core::ptr::null();
static mut MAIN_SP: usize = 0;

static mut TLS_BASE: u64 = 0;
static mut TLS_TP: u64 = 0;
static mut TLS_AREA: usize = 0;
static mut TLS_USED: usize = 0;
static mut TLS_MODID_NEXT: u64 = 1;
const TLS_RESERVE: usize = 1 << 20;
const TCB_SIZE: usize = 256;

static mut DL_ERR: [u8; 256] = [0; 256];
static mut DL_ERR_OUT: [u8; 256] = [0; 256];

unsafe fn set_error(msg: &[u8]) {
    let n = if msg.len() > 255 { 255 } else { msg.len() };
    memcpy(DL_ERR.as_mut_ptr(), msg.as_ptr(), n);
    DL_ERR[n] = 0;
}
unsafe fn set_error_cstr(prefix: &[u8], s: *const u8) {
    let mut n = 0usize;
    while n < 255 && n < prefix.len() {
        DL_ERR[n] = prefix[n];
        n += 1;
    }
    if !s.is_null() {
        let mut i = 0usize;
        while n < 255 && *s.add(i) != 0 {
            DL_ERR[n] = *s.add(i);
            n += 1;
            i += 1;
        }
    }
    DL_ERR[n] = 0;
}

unsafe fn auxv_get(key: u64) -> u64 {
    let mut p = AUXV;
    if p.is_null() {
        return 0;
    }
    loop {
        let k = *p;
        let v = *p.add(1);
        if k == 0 {
            return 0;
        }
        if k == key {
            return v;
        }
        p = p.add(2);
    }
}

// ---------------------------------------------------------------------------
// Symbol table bounds, version helpers, lookup.
// ---------------------------------------------------------------------------
unsafe fn sym_at(m: *mut Module, i: usize) -> *const Elf64Sym {
    let stride = if (*m).syment >= 24 { (*m).syment } else { 24 };
    ((*m).dynsym as *const u8).add(i * stride) as *const Elf64Sym
}

unsafe fn compute_nsyms(m: *mut Module) {
    if (*m).hash != 0 {
        let nchain = u32_at((*m).hash as *const u8, 4) as usize;
        if nchain > 0 {
            (*m).nsyms = nchain;
            return;
        }
    }
    if (*m).gnu_hash != 0 {
        let h = (*m).gnu_hash as *const u8;
        let nbuckets = u32_at(h, 0) as usize;
        let symoffset = u32_at(h, 4) as usize;
        let bloom_size = u32_at(h, 8) as usize;
        let buckets = h.add(16 + bloom_size * 8);
        let chains = buckets.add(nbuckets * 4);
        let mut maxsym = symoffset;
        let mut i = 0;
        while i < nbuckets {
            let b = u32_at(buckets, i * 4) as usize;
            if b >= symoffset {
                let mut idx = b;
                loop {
                    let c = u32_at(chains, (idx - symoffset) * 4);
                    if idx + 1 > maxsym {
                        maxsym = idx + 1;
                    }
                    if c & 1 != 0 {
                        break;
                    }
                    idx += 1;
                }
            }
            i += 1;
        }
        (*m).nsyms = maxsym;
        return;
    }
    if (*m).dynsym != core::ptr::null() && (*m).dynstr as usize > (*m).dynsym as usize {
        (*m).nsyms = ((*m).dynstr as usize - (*m).dynsym as usize) / 24;
    }
}

unsafe fn verneed_name(m: *mut Module, want: u16) -> *const u8 {
    if (*m).verneed == 0 || (*m).dynstr.is_null() {
        return core::ptr::null();
    }
    let mut vn = (*m).verneed as *const u8;
    let count = if (*m).verneednum == 0 { 64 } else { (*m).verneednum };
    let mut i = 0u64;
    while i < count {
        let cnt = u16_at(vn, 2) as usize;
        let aux_off = u32_at(vn, 8) as usize;
        let next = u32_at(vn, 12) as usize;
        let mut aux = vn.add(aux_off);
        let mut j = 0;
        while j < cnt {
            let other = (u16_at(aux, 6) & 0x7fff) as u16;
            let name_off = u32_at(aux, 8) as usize;
            if other == want {
                return (*m).dynstr.add(name_off);
            }
            let n = u32_at(aux, 12) as usize;
            if n == 0 {
                break;
            }
            aux = aux.add(n);
            j += 1;
        }
        if next == 0 {
            break;
        }
        vn = vn.add(next);
        i += 1;
    }
    core::ptr::null()
}

unsafe fn verdef_name(m: *mut Module, want: u16) -> *const u8 {
    if (*m).verdef == 0 || (*m).dynstr.is_null() {
        return core::ptr::null();
    }
    let mut vd = (*m).verdef as *const u8;
    let count = if (*m).verdefnum == 0 { 64 } else { (*m).verdefnum };
    let mut i = 0u64;
    while i < count {
        let ndx = u16_at(vd, 4) & 0x7fff;
        let cnt = u16_at(vd, 6);
        let aux_off = u32_at(vd, 12) as usize;
        let next = u32_at(vd, 16) as usize;
        if ndx == want && cnt > 0 {
            let aux = vd.add(aux_off);
            let name_off = u32_at(aux, 0) as usize;
            return (*m).dynstr.add(name_off);
        }
        if next == 0 {
            break;
        }
        vd = vd.add(next);
        i += 1;
    }
    core::ptr::null()
}

unsafe fn symbol_version_name(m: *mut Module, idx: usize) -> *const u8 {
    if (*m).versym.is_null() {
        return core::ptr::null();
    }
    let vs = *(*m).versym.add(idx);
    let v = vs & 0x7fff;
    if v <= 1 {
        return core::ptr::null();
    }
    let n = verneed_name(m, v);
    if !n.is_null() {
        return n;
    }
    verdef_name(m, v)
}

#[derive(Clone, Copy)]
struct Resolution {
    found: bool,
    addr: u64,
    is_tls: bool,
    tls_mod: *mut Module,
    bind: u8,
}

impl Resolution {
    fn none() -> Resolution {
        Resolution { found: false, addr: 0, is_tls: false, tls_mod: core::ptr::null_mut(), bind: 0 }
    }
}

unsafe fn lookup_in_module(m: *mut Module, name: *const u8, req_ver: *const u8) -> Resolution {
    if m.is_null() || (*m).closed || (*m).dynsym.is_null() || (*m).dynstr.is_null() {
        return Resolution::none();
    }
    let mut best = Resolution::none();
    let n = (*m).nsyms;
    let mut i = 1usize;
    while i < n {
        let s = sym_at(m, i);
        let sn = (*s).st_name;
        let shndx = (*s).st_shndx;
        let info = (*s).st_info;
        let bind = info >> 4;
        let stype = info & 0xf;
        let other = (*s).st_other & 3;
        if sn != 0 && shndx != 0 && (bind == STB_GLOBAL || bind == STB_WEAK || bind == 10)
            && other != 1 && other != 2
        {
            let sname = (*m).dynstr.add(sn as usize);
            if cstr_eq(sname, name) {
                let mut ver_ok = true;
                if !(*m).versym.is_null() {
                    let vs = *(*m).versym.add(i);
                    let vidx = vs & 0x7fff;
                    if !req_ver.is_null() {
                        if vidx <= 1 {
                            ver_ok = false;
                        } else {
                            let cver = verdef_name(m, vidx);
                            if cver.is_null() || !cstr_eq(cver, req_ver) {
                                ver_ok = false;
                            }
                        }
                    } else if vs & 0x8000 != 0 {
                        ver_ok = false;
                    }
                } else if !req_ver.is_null() {
                    // Unversioned provider: still accept as a fallback.
                }
                if ver_ok {
                    let mut addr = if shndx == 0xff1 {
                        (*s).st_value
                    } else if stype == STT_TLS {
                        (*s).st_value
                    } else {
                        (*m).load_bias.wrapping_add((*s).st_value)
                    };
                    if stype == 10 && shndx != 0xff1 {
                        // STT_GNU_IFUNC: the symbol value is a resolver.
                        let resolver: extern "C" fn() -> u64 = core::mem::transmute(addr as usize);
                        addr = resolver();
                    }
                    let r = Resolution {
                        found: true,
                        addr,
                        is_tls: stype == STT_TLS,
                        tls_mod: m,
                        bind,
                    };
                    if bind != STB_WEAK {
                        return r;
                    }
                    if !best.found {
                        best = r;
                    }
                }
            }
        }
        i += 1;
    }
    best
}

unsafe fn lookup_global(name: *const u8, req_ver: *const u8) -> Resolution {
    let mut weak = Resolution::none();
    let mut i = 0usize;
    while i < MOD_COUNT {
        let m = ALL_MODS[i];
        if !m.is_null() && (*m).global && !(*m).closed {
            let r = lookup_in_module(m, name, req_ver);
            if r.found {
                if r.bind != STB_WEAK {
                    return r;
                }
                if !weak.found {
                    weak = r;
                }
            }
        }
        i += 1;
    }
    weak
}

unsafe fn resolve_symbol_or_fatal(m: *mut Module, symidx: usize, sym: *const Elf64Sym) -> Resolution {
    let name = (*m).dynstr.add((*sym).st_name as usize);
    let req_ver = symbol_version_name(m, symidx);
    let r = lookup_global(name, req_ver);
    if r.found {
        return r;
    }
    let bind = (*sym).st_info >> 4;
    if bind == STB_WEAK {
        return Resolution { found: true, addr: 0, is_tls: false, tls_mod: core::ptr::null_mut(), bind };
    }
    wr_str(2, b"ld-airlibc.so: undefined symbol: ");
    wr_cstr(2, name);
    wr_str(2, b" (in ");
    wr_cstr(2, (*m).path);
    wr_str(2, b")\n");
    sys_exit(127)
}

// ---------------------------------------------------------------------------
// TLS allocation (static TLS in variant II before the thread pointer).
// ---------------------------------------------------------------------------
unsafe fn align_up(v: usize, a: usize) -> usize {
    if a <= 1 {
        return v;
    }
    (v + a - 1) & !(a - 1)
}

unsafe fn init_tls_area() {
    let total = TLS_RESERVE + TCB_SIZE;
    let p = sys_mmap(total, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS);
    if p.is_null() {
        fatal(b"cannot allocate TLS area");
    }
    TLS_BASE = p as u64;
    TLS_TP = TLS_BASE + TLS_RESERVE as u64;
    TLS_AREA = TLS_RESERVE;
    TLS_USED = 0;
    put_u64(TLS_TP as *mut u8, TLS_TP);
    put_u64((TLS_TP + 8) as *mut u8, 0);
}

unsafe fn alloc_module_tls(m: *mut Module) {
    if !(*m).has_tls || (*m).tls_memsz == 0 {
        return;
    }
    let mut align = (*m).tls_align as usize;
    if align < 16 {
        align = 16;
    }
    // p_align is a power of two in practice; cap to avoid a huge gap.
    if align > 4096 {
        align = 4096;
    }
    let memsz = align_up((*m).tls_memsz as usize, 16);
    let mut used = TLS_USED + memsz;
    used = align_up(used, align);
    if used > TLS_AREA {
        fatal(b"static TLS area exhausted");
    }
    TLS_USED = used;
    let block = TLS_TP - used as u64;
    (*m).tls_modid = TLS_MODID_NEXT;
    TLS_MODID_NEXT += 1;
    (*m).tls_tpoff = -(used as i64);
    (*m).tls_block = block;
}

unsafe fn copy_module_tls(m: *mut Module) {
    if !(*m).has_tls || (*m).tls_block == 0 || (*m).tls_filesz == 0 {
        return;
    }
    let src = ((*m).load_bias + (*m).tls_vaddr) as *const u8;
    let dst = (*m).tls_block as *mut u8;
    memcpy(dst, src, (*m).tls_filesz as usize);
}

unsafe fn setup_thread_pointer() {
    put_u64(TLS_TP as *mut u8, TLS_TP);
    put_u64((TLS_TP + 8) as *mut u8, 0);
    // arch_prctl(ARCH_SET_FS = 0x1002, TP)
    let _ = sc2(SYS_ARCH_PRCTL, 0x1002, TLS_TP as usize);
}

// ---------------------------------------------------------------------------
// Dynamic section parsing and ELF mapping.
// ---------------------------------------------------------------------------
unsafe fn fill_from_phdrs(m: *mut Module, phdr: *const u8, phnum: usize, phent: usize, bias: u64) {
    let mut i = 0usize;
    let mut dyn_vaddr = 0u64;
    while i < phnum {
        let ph = phdr.add(i * phent);
        let p_type = u32_at(ph, 0);
        let p_flags = u32_at(ph, 4);
        let p_offset = u64_at(ph, 8);
        let p_vaddr = u64_at(ph, 16);
        let p_filesz = u64_at(ph, 32);
        let p_memsz = u64_at(ph, 40);
        let p_align = u64_at(ph, 48);
        let _ = p_offset;
        match p_type {
            PT_LOAD => {
                if (*m).nseg < 16 {
                    (*m).segs[(*m).nseg] = Seg { vaddr: p_vaddr, memsz: p_memsz, flags: p_flags };
                    (*m).nseg += 1;
                }
            }
            PT_DYNAMIC => {
                dyn_vaddr = p_vaddr;
            }
            PT_TLS => {
                (*m).has_tls = true;
                (*m).tls_vaddr = p_vaddr;
                (*m).tls_filesz = p_filesz;
                (*m).tls_memsz = p_memsz;
                (*m).tls_align = p_align;
            }
            PT_GNU_RELRO => {
                (*m).relro_vaddr = p_vaddr;
                (*m).relro_memsz = p_memsz;
            }
            _ => {}
        }
        i += 1;
    }
    if dyn_vaddr != 0 {
        (*m).dynamic = (bias + dyn_vaddr) as *const u64;
    } else {
        (*m).dynamic = core::ptr::null();
    }
    let _ = PT_PHDR;
}

unsafe fn parse_dynamic(m: *mut Module) {
    (*m).relaent = 24;
    let mut p = (*m).dynamic;
    if p.is_null() {
        return;
    }
    let bias = (*m).load_bias;
    loop {
        let tag = *p;
        let val = *p.add(1);
        if tag == DT_NULL {
            break;
        }
        let addr = bias.wrapping_add(val);
        match tag {
            DT_STRTAB => {
                if (*m).dynstr.is_null() {
                    (*m).dynstr = addr as *const u8;
                }
            }
            DT_SYMTAB => {
                if (*m).dynsym.is_null() {
                    (*m).dynsym = addr as *const Elf64Sym;
                }
            }
            DT_HASH => {
                if (*m).hash == 0 {
                    (*m).hash = addr;
                }
            }
            DT_GNU_HASH => {
                if (*m).gnu_hash == 0 {
                    (*m).gnu_hash = addr;
                }
            }
            DT_VERSYM => {
                if (*m).versym.is_null() {
                    (*m).versym = addr as *const u16;
                }
            }
            DT_VERDEF => (*m).verdef = addr,
            DT_VERDEFNUM => (*m).verdefnum = val,
            DT_VERNEED => (*m).verneed = addr,
            DT_VERNEEDNUM => (*m).verneednum = val,
            DT_RELA => (*m).rela = addr,
            DT_RELASZ => (*m).relasz = val,
            DT_RELAENT => {
                if val >= 24 {
                    (*m).relaent = val;
                }
            }
            DT_JMPREL => (*m).jmprel = addr,
            DT_PLTRELSZ => (*m).pltrelsz = val,
            DT_PLTREL => (*m).pltrel = val,
            DT_RELR => (*m).relr = addr,
            DT_RELRSZ => (*m).relrsz = val,
            DT_RELRENT => {
                if val >= 8 {
                    (*m).relrent = val;
                }
            }
            DT_INIT => (*m).init = addr,
            DT_FINI => (*m).fini = addr,
            DT_INIT_ARRAY => (*m).init_array = addr,
            DT_INIT_ARRAYSZ => (*m).init_arraysz = val,
            DT_FINI_ARRAY => (*m).fini_array = addr,
            DT_FINI_ARRAYSZ => (*m).fini_arraysz = val,
            DT_PREINIT_ARRAY => (*m).preinit_array = addr,
            DT_PREINIT_ARRAYSZ => (*m).preinit_arraysz = val,
            DT_SONAME => {
                // resolved after dynstr is known; remember raw offset temporarily
                (*m).soname = val as *const u8;
            }
            DT_RPATH => {
                (*m).rpath = val as *const u8;
            }
            DT_RUNPATH => {
                (*m).runpath = val as *const u8;
            }
            _ => {}
        }
        p = p.add(2);
    }
    // soname/rpath/runpath were stored as offsets in the dynamic string table.
    if !(*m).dynstr.is_null() {
        if !(*m).soname.is_null() {
            (*m).soname = (*m).dynstr.add((*m).soname as usize);
            (*m).name = (*m).soname as *mut u8;
        }
        if !(*m).rpath.is_null() {
            (*m).rpath = (*m).dynstr.add((*m).rpath as usize);
        }
        if !(*m).runpath.is_null() {
            (*m).runpath = (*m).dynstr.add((*m).runpath as usize);
        }
    }
    if (*m).syment < 24 {
        (*m).syment = 24;
    }
    compute_nsyms(m);
}

