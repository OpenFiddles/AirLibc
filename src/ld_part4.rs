unsafe fn apply_rela(m: *mut Module, table: u64, size: u64, ent: u64, phase: u8) {
    if table == 0 || size == 0 {
        return;
    }
    let stride = if ent >= 24 { ent as usize } else { 24 };
    let mut off = 0usize;
    let total = size as usize;
    let base = table as *const u8;
    while off + stride <= total {
        let e = base.add(off);
        let r_offset = u64_at(e, 0);
        let r_info = u64_at(e, 8);
        let r_addend = u64_at(e, 16) as i64;
        let r_type = (r_info & 0xffffffff) as u32;
        let symidx = (r_info >> 32) as usize;
        let loc = ((*m).load_bias.wrapping_add(r_offset)) as *mut u8;

        let is_irel = r_type == R_X86_64_IRELATIVE;
        if (phase == 0 && is_irel) || (phase == 1 && !is_irel) {
            off += stride;
            continue;
        }
        match r_type {
            R_X86_64_NONE => {}
            R_X86_64_RELATIVE => {
                let v = (*m).load_bias.wrapping_add(r_addend as u64);
                put_u64(loc, v);
            }
            R_X86_64_IRELATIVE => {
                apply_one_irelative(m, loc, r_addend);
            }
            R_X86_64_64 => {
                let r = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    resolve_symbol_or_fatal(m, symidx, s)
                } else {
                    Resolution { found: true, addr: 0, is_tls: false, tls_mod: core::ptr::null_mut(), bind: 1 }
                };
                let v = if r.is_tls && !r.tls_mod.is_null() {
                    ((*r.tls_mod).tls_tpoff as u64).wrapping_add(r.addr)
                } else {
                    r.addr
                };
                put_u64(loc, v.wrapping_add(r_addend as u64));
            }
            R_X86_64_GLOB_DAT | R_X86_64_JUMP_SLOT => {
                let r = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    resolve_symbol_or_fatal(m, symidx, s)
                } else {
                    Resolution { found: true, addr: 0, is_tls: false, tls_mod: core::ptr::null_mut(), bind: 1 }
                };
                put_u64(loc, r.addr);
            }
            R_X86_64_COPY => {
                let s = sym_at(m, symidx);
                let r = resolve_symbol_or_fatal(m, symidx, s);
                let sz = (*s).st_size as usize;
                if sz > 0 && r.addr != 0 {
                    memcpy(loc, r.addr as *const u8, sz);
                }
            }
            R_X86_64_PC32 => {
                let s = sym_at(m, symidx);
                let r = resolve_symbol_or_fatal(m, symidx, s);
                let p = (*m).load_bias.wrapping_add(r_offset);
                let v = r.addr.wrapping_add(r_addend as u64).wrapping_sub(p) as i32;
                put_u32(loc, v as u32);
            }
            R_X86_64_32 | R_X86_64_32S => {
                let s = sym_at(m, symidx);
                let r = resolve_symbol_or_fatal(m, symidx, s);
                let v = r.addr.wrapping_add(r_addend as u64) as u32;
                put_u32(loc, v);
            }
            R_X86_64_DTPMOD64 => {
                let modid = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    let r = resolve_symbol_or_fatal(m, symidx, s);
                    if !r.tls_mod.is_null() {
                        (*r.tls_mod).tls_modid
                    } else {
                        (*m).tls_modid
                    }
                } else {
                    (*m).tls_modid
                };
                put_u64(loc, modid);
            }
            R_X86_64_DTPOFF64 => {
                let s_off = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    let r = resolve_symbol_or_fatal(m, symidx, s);
                    r.addr
                } else {
                    0
                };
                put_u64(loc, s_off.wrapping_add(r_addend as u64));
            }
            R_X86_64_TPOFF64 => {
                let (off, tpoff) = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    let r = resolve_symbol_or_fatal(m, symidx, s);
                    let tp = if !r.tls_mod.is_null() { (*r.tls_mod).tls_tpoff } else { (*m).tls_tpoff };
                    (r.addr, tp)
                } else {
                    (0u64, (*m).tls_tpoff)
                };
                let v = (tpoff as u64).wrapping_add(off).wrapping_add(r_addend as u64);
                put_u64(loc, v);
            }
            R_X86_64_GOTTPOFF => {
                let (off, tpoff) = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    let r = resolve_symbol_or_fatal(m, symidx, s);
                    let tp = if !r.tls_mod.is_null() { (*r.tls_mod).tls_tpoff } else { (*m).tls_tpoff };
                    (r.addr, tp)
                } else {
                    (0u64, (*m).tls_tpoff)
                };
                let v = (tpoff as u64).wrapping_add(off).wrapping_add(r_addend as u64);
                put_u64(loc, v);
            }
            R_X86_64_TLSDESC => {
                let (off, tpoff) = if symidx != 0 {
                    let s = sym_at(m, symidx);
                    let r = resolve_symbol_or_fatal(m, symidx, s);
                    let tp = if !r.tls_mod.is_null() { (*r.tls_mod).tls_tpoff } else { (*m).tls_tpoff };
                    (r.addr, tp)
                } else {
                    (0u64, (*m).tls_tpoff)
                };
                let addr = TLS_TP.wrapping_add(tpoff as u64).wrapping_add(off).wrapping_add(r_addend as u64);
                put_u64(loc, air_tlsdesc_return as usize as u64);
                put_u64(loc.add(8), addr);
            }
            R_X86_64_TLSGD => {
                // Used as a call to __tls_get_addr; the following relocations
                // carry the DTPMOD64/DTPOFF64 pair. Leave the PLT/GOT pair alone.
            }
            _ => {
                // Ignore unknown relocation types if they do not touch memory.
            }
        }
        off += stride;
    }
}

unsafe fn apply_relr(m: *mut Module) {
    if (*m).relr == 0 || (*m).relrsz == 0 {
        return;
    }
    let entries = ((*m).relrsz as usize) / 8;
    let base = (*m).relr as *const u8;
    let mut where_ptr: u64 = 0;
    let mut i = 0usize;
    let bias = (*m).load_bias;
    while i < entries {
        let e = u64_at(base, i * 8);
        i += 1;
        if e & 1 == 0 {
            where_ptr = bias.wrapping_add(e);
            let v = u64_at(where_ptr as *const u8, 0);
            put_u64(where_ptr as *mut u8, v.wrapping_add(bias));
            where_ptr = where_ptr.wrapping_add(8);
        } else {
            let mut bitmap = e >> 1;
            let mut bit = 0;
            while bit < 63 {
                if bitmap & 1 != 0 {
                    let v = u64_at(where_ptr as *const u8, 0);
                    put_u64(where_ptr as *mut u8, v.wrapping_add(bias));
                }
                where_ptr = where_ptr.wrapping_add(8);
                bitmap >>= 1;
                bit += 1;
            }
        }
    }
}

unsafe fn reloc_table_for(m: *mut Module) -> (u64, u64, u64) {
    if (*m).jmprel != 0 && (*m).pltrelsz != 0 {
        // x86_64 uses RELA (DT_PLTREL == 7); treat as RELA either way.
        ((*m).jmprel, (*m).pltrelsz, 24)
    } else {
        (0, 0, 24)
    }
}

unsafe fn relocate_phase(m: *mut Module, phase: u8) {
    apply_rela(m, (*m).rela, (*m).relasz, (*m).relaent, phase);
    let (jt, js, je) = reloc_table_for(m);
    apply_rela(m, jt, js, je, phase);
    if phase == 0 {
        apply_relr(m);
    }
}

unsafe fn protect_segments(m: *mut Module, apply_relro: bool) {
    let mut i = 0usize;
    while i < (*m).nseg {
        let s = (*m).segs[i];
        let mut prot = 0usize;
        if s.flags & 4 != 0 {
            prot |= PROT_READ;
        }
        if s.flags & 2 != 0 {
            prot |= PROT_WRITE;
        }
        if s.flags & 1 != 0 {
            prot |= PROT_EXEC;
        }
        let start = (((*m).load_bias + s.vaddr) & !0xfff) as usize;
        let end = (((*m).load_bias + s.vaddr + s.memsz + 0xfff) & !0xfff) as usize;
        if end > start {
            let _ = sys_mprotect(start, end - start, prot);
        }
        i += 1;
    }
    if apply_relro && (*m).relro_memsz > 0 {
        let start = (((*m).load_bias + (*m).relro_vaddr) & !0xfff) as usize;
        let end = (((*m).load_bias + (*m).relro_vaddr + (*m).relro_memsz + 0xfff) & !0xfff) as usize;
        if end > start {
            let _ = sys_mprotect(start, end - start, PROT_READ);
        }
    }
}

// ---------------------------------------------------------------------------
// Constructors / destructors.
// ---------------------------------------------------------------------------
unsafe fn run_array(addr: u64, size: u64, reverse: bool) {
    if addr == 0 || size == 0 {
        return;
    }
    let cnt = (size / 8) as usize;
    let arr = addr as *const u64;
    let mut i = 0usize;
    while i < cnt {
        let idx = if reverse { cnt - 1 - i } else { i };
        let f = *arr.add(idx);
        if f != 0 && f != u64::MAX {
            let func: extern "C" fn() = core::mem::transmute(f as usize);
            func();
        }
        i += 1;
    }
}

unsafe fn run_module_init(m: *mut Module, with_preinit: bool) {
    if with_preinit {
        run_array((*m).preinit_array, (*m).preinit_arraysz, false);
    }
    if (*m).init != 0 {
        let f: extern "C" fn() = core::mem::transmute((*m).init as usize);
        f();
    }
    run_array((*m).init_array, (*m).init_arraysz, false);
}

unsafe fn run_module_fini(m: *mut Module) {
    if (*m).fini_done {
        return;
    }
    (*m).fini_done = true;
    run_array((*m).fini_array, (*m).fini_arraysz, true);
    if (*m).fini != 0 {
        let f: extern "C" fn() = core::mem::transmute((*m).fini as usize);
        f();
    }
}

