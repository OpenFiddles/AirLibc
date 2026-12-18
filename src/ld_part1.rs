global_asm!(
    r#"
    .section .text
    .globl _start
    .type _start, @function
_start:
    mov %rsp, %rbx
    mov (%rbx), %rax
    lea 16(%rbx,%rax,8), %rcx      /* envp = argv + argc + 1 */
1:  mov (%rcx), %rax
    test %rax, %rax
    jz 2f
    add $8, %rcx
    jmp 1b
2:  add $8, %rcx                   /* auxv */
    xor %r12d, %r12d               /* base = 0 */
3:  mov (%rcx), %rax
    test %rax, %rax
    jz 4f
    cmp $7, %rax                   /* AT_BASE */
    jne 9f
    mov 8(%rcx), %r12
9:  add $16, %rcx
    jmp 3b
4:
    test %r12, %r12
    jz fatal_no_base

    /* find PT_DYNAMIC from our ELF header at base */
    mov 0x20(%r12), %rax           /* e_phoff */
    lea (%r12,%rax), %r13          /* phdr */
    movzwl 0x38(%r12), %r14d       /* e_phnum */
    movzwl 0x36(%r12), %r15d       /* e_phentsize */
5:  test %r14, %r14
    jz fatal_no_dyn
    cmpl $2, (%r13)                /* PT_DYNAMIC */
    je 6f
    add %r15, %r13
    dec %r14
    jmp 5b
6:  mov 16(%r13), %r13             /* p_vaddr */
    add %r12, %r13                 /* dynamic */

    /* collect DT_STRTAB (r8), DT_SYMTAB (r9), DT_RELA (r14), DT_RELASZ (r15) */
    xor %r14, %r14
    xor %r15, %r15
    xor %r8, %r8
    xor %r9, %r9
    mov %r13, %rax
p1: mov (%rax), %rcx
    test %rcx, %rcx
    jz p1end
    mov 8(%rax), %rdx
    cmp $5, %rcx
    jne a1
    lea (%r12,%rdx), %r8           /* DT_STRTAB */
    jmp n1
a1: cmp $6, %rcx
    jne b1
    lea (%r12,%rdx), %r9           /* DT_SYMTAB */
    jmp n1
b1: cmp $7, %rcx
    jne c1
    lea (%r12,%rdx), %r14          /* DT_RELA */
    jmp n1
c1: cmp $8, %rcx
    jne n1
    mov %rdx, %r15                 /* DT_RELASZ */
n1: add $16, %rax
    jmp p1
p1end:
    test %r14, %r14
    jz rela_done
    test %r15, %r15
    jz rela_done
    xor %rcx, %rcx
rela_loop:
    cmp %r15, %rcx
    jae rela_done
    lea (%r14,%rcx), %rax
    mov (%rax), %rdx               /* r_offset */
    mov 8(%rax), %rsi              /* r_info */
    mov 16(%rax), %rdi             /* r_addend */
    lea (%r12,%rdx), %rdx          /* loc */
    mov %esi, %r10d                /* type */
    cmp $8, %r10d
    jne r_not_rel
    lea (%r12,%rdi), %r11
    mov %r11, (%rdx)
    jmp r_next
r_not_rel:
    cmp $6, %r10d
    je r_sym
    cmp $7, %r10d
    je r_sym
    cmp $1, %r10d
    jne r_next
r_sym:
    mov %rsi, %r11
    shr $32, %r11                  /* sym index */
    imul $24, %r11, %r11
    mov 8(%r9,%r11), %r11          /* st_value */
    lea (%r12,%r11), %r11
    add %rdi, %r11
    mov %r11, (%rdx)
r_next:
    add $24, %rcx
    jmp rela_loop
rela_done:

    /* DT_RELR (36) / DT_RELRSZ (35) */
    xor %r8, %r8
    xor %r9, %r9
    mov %r13, %rax
p2: mov (%rax), %rcx
    test %rcx, %rcx
    jz p2end
    mov 8(%rax), %rdx
    cmp $36, %rcx
    jne e1
    lea (%r12,%rdx), %r8
    jmp e2
e1: cmp $35, %rcx
    jne e2
    mov %rdx, %r9
e2: add $16, %rax
    jmp p2
p2end:
    test %r8, %r8
    jz self_done
    xor %rcx, %rcx
    xor %r10, %r10
relr_loop:
    cmp %r9, %rcx
    jae self_done
    mov (%r8,%rcx), %rax
    add $8, %rcx
    test $1, %rax
    jnz relr_bitmap
    lea (%r12,%rax), %r10
    add %r12, (%r10)
    add $8, %r10
    jmp relr_loop
relr_bitmap:
    mov %rax, %r11
    shr $1, %r11
    mov $63, %edx
relr_bits:
    test $1, %r11
    jz relr_nb
    add %r12, (%r10)
relr_nb:
    add $8, %r10
    shr $1, %r11
    dec %edx
    jnz relr_bits
    jmp relr_loop

self_done:
    mov %rbx, %rsp
    and $-16, %rsp
    mov %rbx, %rdi
    call ld_main
    ud2

fatal_no_base:
    mov $2, %edi
    lea msg_no_base(%rip), %rsi
    mov $24, %edx
    mov $1, %eax
    syscall
    mov $231, %eax
    mov $127, %edi
    syscall
fatal_no_dyn:
    mov $2, %edi
    lea msg_no_dyn(%rip), %rsi
    mov $23, %edx
    mov $1, %eax
    syscall
    mov $231, %eax
    mov $127, %edi
    syscall

.section .rodata
msg_no_base: .ascii "ld-airlibc: no AT_BASE\n"
msg_no_dyn:  .ascii "ld-airlibc: no dynamic\n"
.section .note.GNU-stack,"",@progbits
"#,
    options(att_syntax)
);

global_asm!(
    r#"
    .section .text
    .globl air_jump_entry
    .type air_jump_entry, @function
air_jump_entry:
    mov %rdi, %rsp
    xor %ebp, %ebp
    xor %edx, %edx
    jmp *%rsi
    .size air_jump_entry, .-air_jump_entry

    .section .text
    .globl air_tlsdesc_return
    .type air_tlsdesc_return, @function
air_tlsdesc_return:
    mov %rdi, %rax
    ret
    .size air_tlsdesc_return, .-air_tlsdesc_return
    .section .note.GNU-stack,"",@progbits
"#,
    options(att_syntax)
);

extern "C" {
    fn air_jump_entry(sp: usize, entry: usize) -> !;
    fn air_tlsdesc_return(arg: u64) -> u64;
}

#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    unsafe { fatal(b"internal panic") }
}

#[no_mangle]
pub extern "C" fn rust_eh_personality() {}

#[no_mangle]
pub extern "C" fn __rustc_panic_abort() -> ! {
    unsafe { fatal(b"abort") }
}

// ---------------------------------------------------------------------------
// Syscalls and memory primitives (no libc yet).
// ---------------------------------------------------------------------------
const SYS_READ: usize = 0;
const SYS_WRITE: usize = 1;
const SYS_OPEN: usize = 2;
const SYS_CLOSE: usize = 3;
const SYS_FSTAT: usize = 5;
const SYS_MMAP: usize = 9;
const SYS_MPROTECT: usize = 10;
const SYS_MUNMAP: usize = 11;
const SYS_ARCH_PRCTL: usize = 158;
const SYS_EXIT_GROUP: usize = 231;
const SYS_READLINK: usize = 89;

const PROT_NONE: usize = 0;
const PROT_READ: usize = 1;
const PROT_WRITE: usize = 2;
const PROT_EXEC: usize = 4;
const MAP_PRIVATE: usize = 0x02;
const MAP_ANONYMOUS: usize = 0x20;
const MAP_FIXED: usize = 0x10;
const O_RDONLY: usize = 0;

#[inline(always)]
unsafe fn sc6(n: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize, a6: usize) -> isize {
    let r: isize;
    asm!(
        "syscall",
        inlateout("rax") n as isize => r,
        in("rdi") a1, in("rsi") a2, in("rdx") a3,
        in("r10") a4, in("r8") a5, in("r9") a6,
        out("rcx") _, out("r11") _,
        options(nostack)
    );
    r
}
#[inline(always)]
unsafe fn sc3(n: usize, a1: usize, a2: usize, a3: usize) -> isize {
    sc6(n, a1, a2, a3, 0, 0, 0)
}
#[inline(always)]
unsafe fn sc2(n: usize, a1: usize, a2: usize) -> isize {
    sc6(n, a1, a2, 0, 0, 0, 0)
}
#[inline(always)]
unsafe fn sc1(n: usize, a1: usize) -> isize {
    sc6(n, a1, 0, 0, 0, 0, 0)
}

unsafe fn sys_write(fd: i32, p: *const u8, n: usize) {
    let _ = sc3(SYS_WRITE, fd as usize, p as usize, n);
}
unsafe fn sys_exit(code: i32) -> ! {
    let _ = sc1(SYS_EXIT_GROUP, code as usize);
    loop {}
}
unsafe fn sys_mmap(len: usize, prot: usize, flags: usize) -> *mut u8 {
    let r = sc6(SYS_MMAP, 0, len, prot, flags, usize::MAX, 0);
    if r < 0 && r > -4096 {
        core::ptr::null_mut()
    } else {
        r as *mut u8
    }
}
unsafe fn sys_mmap_fixed(addr: usize, len: usize, prot: usize, flags: usize) -> *mut u8 {
    let r = sc6(SYS_MMAP, addr, len, prot, flags, usize::MAX, 0);
    if r < 0 && r > -4096 {
        core::ptr::null_mut()
    } else {
        r as *mut u8
    }
}
unsafe fn sys_mprotect(addr: usize, len: usize, prot: usize) -> i32 {
    let r = sc3(SYS_MPROTECT, addr, len, prot);
    if r < 0 { -1 } else { 0 }
}
unsafe fn sys_munmap(addr: usize, len: usize) {
    let _ = sc2(SYS_MUNMAP, addr, len);
}

#[no_mangle]
pub unsafe extern "C" fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n {
        core::ptr::write_volatile(dst.add(i), core::ptr::read_volatile(src.add(i)));
        i += 1;
    }
    dst
}
#[no_mangle]
pub unsafe extern "C" fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    if (dst as usize) < (src as usize) {
        memcpy(dst, src, n)
    } else {
        let mut i = n;
        while i > 0 {
            i -= 1;
            core::ptr::write_volatile(dst.add(i), core::ptr::read_volatile(src.add(i)));
        }
        dst
    }
}
#[no_mangle]
pub unsafe extern "C" fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n {
        core::ptr::write_volatile(dst.add(i), c as u8);
        i += 1;
    }
    dst
}
#[no_mangle]
pub unsafe extern "C" fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let x = core::ptr::read_volatile(a.add(i));
        let y = core::ptr::read_volatile(b.add(i));
        if x != y {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    memcmp(a, b, n)
}
#[no_mangle]
pub unsafe extern "C" fn strlen(p: *const u8) -> usize {
    let mut n = 0usize;
    while *p.add(n) != 0 {
        n += 1;
    }
    n
}

unsafe fn slen(mut p: *const u8) -> usize {
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    n
}
unsafe fn cstr_eq(a: *const u8, b: *const u8) -> bool {
    if a.is_null() || b.is_null() {
        return false;
    }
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
unsafe fn cstr_starts(a: *const u8, pre: &[u8]) -> bool {
    let mut i = 0;
    while i < pre.len() {
        if *a.add(i) != pre[i] {
            return false;
        }
        i += 1;
    }
    true
}
unsafe fn wr_str(fd: i32, s: &[u8]) {
    sys_write(fd, s.as_ptr(), s.len());
}
unsafe fn wr_cstr(fd: i32, s: *const u8) {
    if s.is_null() {
        return;
    }
    sys_write(fd, s, slen(s));
}
unsafe fn wr_hex(fd: i32, v: u64) {
    let mut buf = [0u8; 18];
    buf[0] = b'0';
    buf[1] = b'x';
    let hex = b"0123456789abcdef";
    let mut i = 2;
    let mut started = false;
    let mut sh = 60i32;
    while sh >= 0 {
        let d = ((v >> sh) & 0xf) as usize;
        if d != 0 || started || sh == 0 {
            buf[i] = hex[d];
            i += 1;
            started = true;
        }
        sh -= 4;
    }
    sys_write(fd, buf.as_ptr(), i);
}

unsafe fn fatal(msg: &[u8]) -> ! {
    wr_str(2, b"ld-airlibc.so: ");
    wr_str(2, msg);
    wr_str(2, b"\n");
    sys_exit(127)
}
unsafe fn fatal_cstr(msg: &[u8], s: *const u8) -> ! {
    wr_str(2, b"ld-airlibc.so: ");
    wr_str(2, msg);
    wr_cstr(2, s);
    wr_str(2, b"\n");
    sys_exit(127)
}

unsafe fn u16_at(p: *const u8, off: usize) -> u16 {
    let b = [*p.add(off), *p.add(off + 1)];
    u16::from_le_bytes(b)
}
unsafe fn u32_at(p: *const u8, off: usize) -> u32 {
    let b = [*p.add(off), *p.add(off + 1), *p.add(off + 2), *p.add(off + 3)];
    u32::from_le_bytes(b)
}
unsafe fn u64_at(p: *const u8, off: usize) -> u64 {
    let mut b = [0u8; 8];
    let mut i = 0;
    while i < 8 {
        b[i] = *p.add(off + i);
        i += 1;
    }
    u64::from_le_bytes(b)
}
unsafe fn put_u64(p: *mut u8, v: u64) {
    let b = v.to_le_bytes();
    let mut i = 0;
    while i < 8 {
        *p.add(i) = b[i];
        i += 1;
    }
}
unsafe fn put_u32(p: *mut u8, v: u32) {
    let b = v.to_le_bytes();
    let mut i = 0;
    while i < 4 {
        *p.add(i) = b[i];
        i += 1;
    }
}

#[repr(C)]
struct Stat {
    st_dev: u64,
    st_ino: u64,
    st_nlink: u64,
    st_mode: u32,
    st_uid: u32,
    st_gid: u32,
    __pad0: u32,
    st_rdev: u64,
    st_size: i64,
    st_blksize: i64,
    st_blocks: i64,
    st_atime: i64,
    st_atime_nsec: i64,
    st_mtime: i64,
    st_mtime_nsec: i64,
    st_ctime: i64,
    st_ctime_nsec: i64,
    __unused: [i64; 3],
}

fn stat_zero() -> Stat {
    Stat {
        st_dev: 0, st_ino: 0, st_nlink: 0, st_mode: 0, st_uid: 0, st_gid: 0,
        __pad0: 0, st_rdev: 0, st_size: 0, st_blksize: 0, st_blocks: 0,
        st_atime: 0, st_atime_nsec: 0, st_mtime: 0, st_mtime_nsec: 0,
        st_ctime: 0, st_ctime_nsec: 0, __unused: [0; 3],
    }
}

// ---------------------------------------------------------------------------
// Simple bump arena for persistent loader structures.
// ---------------------------------------------------------------------------
static mut ARENA_CUR: usize = 0;
static mut ARENA_END: usize = 0;

unsafe fn arena_alloc(n: usize) -> *mut u8 {
    let mut want = (n + 15) & !15usize;
    if want == 0 {
        want = 16;
    }
    let cur = (ARENA_CUR + 15) & !15usize;
    if cur == 0 || cur + want > ARENA_END {
        let chunk = if want > (1 << 20) {
            (want + 0xfff) & !0xfff
        } else {
            1 << 20
        };
        let p = sys_mmap(chunk, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS);
        if p.is_null() {
            fatal(b"arena out of memory");
        }
        ARENA_CUR = p as usize;
        ARENA_END = ARENA_CUR + chunk;
    }
    let p = ARENA_CUR as *mut u8;
    ARENA_CUR += want;
    p
}
unsafe fn arena_zero(n: usize) -> *mut u8 {
    let p = arena_alloc(n);
    memset(p, 0, n);
    p
}
unsafe fn arena_str(src: *const u8) -> *mut u8 {
    let n = slen(src);
    let p = arena_alloc(n + 1);
    memcpy(p, src, n + 1);
    p
}
unsafe fn arena_join(a: *const u8, b: *const u8) -> *mut u8 {
    let la = slen(a);
    let lb = slen(b);
    let p = arena_alloc(la + lb + 1);
    memcpy(p, a, la);
    memcpy(p.add(la), b, lb + 1);
    p
}

/// Read a whole file into an anonymous mapping. Returns (ptr, size).
unsafe fn read_file(path: *const u8, size_out: &mut usize) -> *mut u8 {
    let fd = sc3(SYS_OPEN, path as usize, O_RDONLY, 0);
    if fd < 0 {
        return core::ptr::null_mut();
    }
    let mut st = stat_zero();
    let r = sc2(SYS_FSTAT, fd as usize, &mut st as *mut Stat as usize);
    if r < 0 || st.st_size <= 0 {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return core::ptr::null_mut();
    }
    let size = st.st_size as usize;
    let buf = sys_mmap(size, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANONYMOUS);
    if buf.is_null() {
        let _ = sc1(SYS_CLOSE, fd as usize);
        return core::ptr::null_mut();
    }
    let mut off = 0usize;
    while off < size {
        let n = sc3(SYS_READ, fd as usize, buf.add(off) as usize, size - off);
        if n <= 0 {
            break;
        }
        off += n as usize;
    }
    let _ = sc1(SYS_CLOSE, fd as usize);
    if off != size {
        sys_munmap(buf as usize, size);
        return core::ptr::null_mut();
    }
    *size_out = size;
    buf
}

// ---------------------------------------------------------------------------
// ELF structures and dynamic tags.
// ---------------------------------------------------------------------------
const PT_LOAD: u32 = 1;
const PT_DYNAMIC: u32 = 2;
const PT_PHDR: u32 = 6;
const PT_TLS: u32 = 7;
const PT_GNU_RELRO: u32 = 0x6474e552;

const DT_NULL: u64 = 0;
const DT_NEEDED: u64 = 1;
const DT_PLTRELSZ: u64 = 2;
const DT_HASH: u64 = 4;
const DT_STRTAB: u64 = 5;
const DT_SYMTAB: u64 = 6;
const DT_RELA: u64 = 7;
const DT_RELASZ: u64 = 8;
const DT_RELAENT: u64 = 9;
const DT_INIT: u64 = 12;
const DT_FINI: u64 = 13;
const DT_SONAME: u64 = 14;
const DT_RPATH: u64 = 15;
const DT_PLTREL: u64 = 20;
const DT_JMPREL: u64 = 23;
const DT_INIT_ARRAY: u64 = 25;
const DT_FINI_ARRAY: u64 = 26;
const DT_INIT_ARRAYSZ: u64 = 27;
const DT_FINI_ARRAYSZ: u64 = 28;
const DT_RUNPATH: u64 = 29;
const DT_PREINIT_ARRAY: u64 = 32;
const DT_PREINIT_ARRAYSZ: u64 = 33;
const DT_RELRSZ: u64 = 35;
const DT_RELR: u64 = 36;
const DT_RELRENT: u64 = 37;
const DT_GNU_HASH: u64 = 0x6ffffef5;
const DT_VERSYM: u64 = 0x6ffffff0;
const DT_VERDEF: u64 = 0x6ffffffc;
const DT_VERDEFNUM: u64 = 0x6ffffffd;
const DT_VERNEED: u64 = 0x6ffffffe;
const DT_VERNEEDNUM: u64 = 0x6fffffff;

const R_X86_64_NONE: u32 = 0;
const R_X86_64_64: u32 = 1;
const R_X86_64_PC32: u32 = 2;
const R_X86_64_COPY: u32 = 5;
const R_X86_64_GLOB_DAT: u32 = 6;
const R_X86_64_JUMP_SLOT: u32 = 7;
const R_X86_64_RELATIVE: u32 = 8;
const R_X86_64_32: u32 = 10;
const R_X86_64_32S: u32 = 11;
const R_X86_64_DTPMOD64: u32 = 16;
const R_X86_64_DTPOFF64: u32 = 17;
const R_X86_64_TPOFF64: u32 = 18;
const R_X86_64_TLSGD: u32 = 19;
const R_X86_64_GOTTPOFF: u32 = 22;
const R_X86_64_TLSDESC: u32 = 36;
const R_X86_64_IRELATIVE: u32 = 37;

const STB_LOCAL: u8 = 0;
const STB_GLOBAL: u8 = 1;
const STB_WEAK: u8 = 2;

const STT_TLS: u8 = 6;

#[repr(C)]
#[derive(Clone, Copy)]
struct Elf64Sym {
    st_name: u32,
    st_info: u8,
    st_other: u8,
    st_shndx: u16,
    st_value: u64,
    st_size: u64,
}

#[derive(Clone, Copy)]
struct Seg {
    vaddr: u64,
    memsz: u64,
    flags: u32,
}

