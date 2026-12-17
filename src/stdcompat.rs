//! Compatibility surface used by Rust `std` programs linked against AirLibc.
//! These are the symbols Rust's x86_64-unknown-linux-gnu standard library calls.

use crate::sys;
use crate::sys::sc;
use core::sync::atomic::{AtomicUsize, Ordering};

const AT_NULL: u64 = 0;
const AUX_MAX: usize = 40;
static mut AUX_KEYS: [u64; AUX_MAX] = [0; AUX_MAX];
static mut AUX_VALS: [u64; AUX_MAX] = [0; AUX_MAX];

pub unsafe fn init_auxv(envp: *const *const u8) {
    let mut p = envp;
    while !(*p).is_null() {
        p = p.add(1);
    }
    p = p.add(1);
    let mut i = 0usize;
    loop {
        let key = *(p as *const u64);
        let val = *((p as *const u64).add(1));
        p = (p as *const u64).add(2) as *const *const u8;
        if key == AT_NULL || i >= AUX_MAX {
            break;
        }
        AUX_KEYS[i] = key;
        AUX_VALS[i] = val;
        i += 1;
    }
}

#[no_mangle]
pub extern "C" fn getauxval(kind: u64) -> u64 {
    unsafe {
        for i in 0..AUX_MAX {
            if AUX_KEYS[i] == 0 {
                break;
            }
            if AUX_KEYS[i] == kind {
                return AUX_VALS[i];
            }
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn open64(path: *const u8, flags: i32, mode: u32) -> i32 {
    sys::open(path, flags, mode)
}

#[no_mangle]
pub unsafe extern "C" fn stat64(path: *const u8, st: *mut sys::Stat) -> i32 {
    sys::stat(path, st)
}

#[no_mangle]
pub unsafe extern "C" fn lstat64(path: *const u8, st: *mut sys::Stat) -> i32 {
    sys::lstat(path, st)
}

#[no_mangle]
pub unsafe extern "C" fn fstat64(fd: i32, st: *mut sys::Stat) -> i32 {
    sys::fstat(fd, st)
}

#[no_mangle]
pub unsafe extern "C" fn fstatat64(dirfd: i32, path: *const u8, st: *mut sys::Stat, flags: i32) -> i32 {
    sys::fstatat(dirfd, path, st, flags)
}

#[no_mangle]
pub unsafe extern "C" fn mmap64(addr: *mut u8, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8 {
    sys::mmap(addr, len, prot, flags, fd, off)
}

#[no_mangle]
pub unsafe extern "C" fn lseek64(fd: i32, off: i64, whence: i32) -> i64 {
    sys::lseek(fd, off, whence)
}

#[repr(C)]
pub struct IoVec {
    pub base: *const u8,
    pub len: usize,
}

#[no_mangle]
pub unsafe extern "C" fn writev(fd: i32, iov: *const IoVec, cnt: i32) -> isize {
    sys::cvt(sc(20, fd as usize, iov as usize, cnt as usize, 0, 0, 0))
}

#[no_mangle]
pub extern "C" fn __xpg_strerror_r(errnum: i32, buf: *mut u8, buflen: usize) -> i32 {
    if buf.is_null() || buflen == 0 {
        return 22;
    }
    let msg = crate::errno::strerror(errnum);
    unsafe {
        let mut i = 0usize;
        while i + 1 < buflen {
            let c = *msg.add(i);
            if c == 0 {
                break;
            }
            *buf.add(i) = c;
            i += 1;
        }
        *buf.add(i) = 0;
    }
    0
}

core::arch::global_asm!(
    r#"
    .section .text
    .globl syscall
    .type syscall, @function
syscall:
    mov %rdi, %rax
    mov %rsi, %rdi
    mov %rdx, %rsi
    mov %rcx, %rdx
    mov %r8, %r10
    mov %r9, %r8
    mov 8(%rsp), %r9
    syscall
    ret
    .size syscall, .-syscall
    .section .note.GNU-stack,"",@progbits
"#,
    options(att_syntax)
);

#[no_mangle]
pub unsafe extern "C" fn pause() -> i32 {
    sys::cvt(sc(34, 0, 0, 0, 0, 0, 0)) as i32
}

#[repr(C)]
pub struct SigAltStack {
    pub ss_sp: *mut u8,
    pub ss_flags: i32,
    pub ss_size: usize,
}

#[no_mangle]
pub unsafe extern "C" fn sigaltstack(ss: *const SigAltStack, old: *mut SigAltStack) -> i32 {
    sys::cvt(sc(131, ss as usize, old as usize, 0, 0, 0, 0)) as i32
}

#[repr(C)]
pub struct Phdr {
    pub p_type: u32,
    pub p_flags: u32,
    pub p_offset: u64,
    pub p_vaddr: u64,
    pub p_paddr: u64,
    pub p_filesz: u64,
    pub p_memsz: u64,
    pub p_align: u64,
}

#[repr(C)]
pub struct DlPhdrInfo {
    pub dlpi_addr: u64,
    pub dlpi_name: *const u8,
    pub dlpi_phdr: *const Phdr,
    pub dlpi_phnum: u16,
    pub dlpi_adds: u64,
    pub dlpi_subs: u64,
    pub dlpi_tls_modid: usize,
    pub dlpi_tls_data: *mut u8,
}

#[no_mangle]
pub unsafe extern "C" fn dl_iterate_phdr(
    callback: Option<extern "C" fn(*mut DlPhdrInfo, usize, *mut u8) -> i32>,
    data: *mut u8,
) -> i32 {
    let Some(cb) = callback else { return 0 };
    let phdr = getauxval(3) as *const Phdr;
    if phdr.is_null() {
        return 0;
    }
    let mut info = DlPhdrInfo {
        dlpi_addr: 0,
        dlpi_name: b"\0".as_ptr(),
        dlpi_phdr: phdr,
        dlpi_phnum: getauxval(5) as u16,
        dlpi_adds: 1,
        dlpi_subs: 0,
        dlpi_tls_modid: 0,
        dlpi_tls_data: core::ptr::null_mut(),
    };
    cb(&mut info, core::mem::size_of::<DlPhdrInfo>(), data)
}

#[no_mangle]
pub extern "C" fn _dl_find_object(_addr: *mut u8, _result: *mut u8) -> i32 {
    -1
}

#[no_mangle]
pub unsafe extern "C" fn __libc_start_main(
    main: Option<extern "C" fn(i32, *const *const u8, *const *const u8) -> i32>,
    argc: i32,
    argv: *const *const u8,
    init: Option<extern "C" fn()>,
    fini: Option<extern "C" fn()>,
    rtld_fini: Option<extern "C" fn()>,
    stack_end: *mut u8,
) -> i32 {
    let _ = (fini, rtld_fini, stack_end);
    if let Some(f) = init {
        f();
    }
    let code = if let Some(m) = main {
        m(argc, argv, argv.add(argc as usize + 1) as *const *const u8)
    } else {
        0
    };
    crate::start::exit(code)
}

// ---- pthread attribute support for Rust std --------------------------------

const ATTR_STACK_OFF: usize = 0;
const ATTR_SIZE_OFF: usize = 8;
const ATTR_GUARD_OFF: usize = 16;

#[no_mangle]
pub unsafe extern "C" fn pthread_attr_getguardsize(attr: *const u8, guard: *mut usize) -> i32 {
    if !guard.is_null() {
        *guard = if attr.is_null() { 4096 } else { *(attr.add(ATTR_GUARD_OFF) as *const usize) };
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_attr_getstack(attr: *const u8, stackaddr: *mut *mut u8, stacksize: *mut usize) -> i32 {
    if !attr.is_null() {
        if !stackaddr.is_null() { *stackaddr = *(attr.add(ATTR_STACK_OFF) as *const *mut u8); }
        if !stacksize.is_null() { *stacksize = *(attr.add(ATTR_SIZE_OFF) as *const usize); }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_getattr_np(th: *mut u8, attr: *mut u8) -> i32 {
    if attr.is_null() { return 22; }
    for i in 0..56 { *attr.add(i) = 0; }
    let th = th as *mut crate::pthread::Thread;
    let (base, size) = if !th.is_null() && !(*th).stack.is_null() {
        ((*th).stack, (*th).stack_size)
    } else {
        let sp: usize;
        core::arch::asm!("mov %rsp, {}", out(reg) sp, options(att_syntax));
        let size = 8 * 1024 * 1024usize;
        let base = ((sp + 4095) & !4095usize).saturating_sub(size) as *mut u8;
        (base, size)
    };
    *(attr.add(ATTR_STACK_OFF) as *mut *mut u8) = base;
    *(attr.add(ATTR_SIZE_OFF) as *mut usize) = size;
    *(attr.add(ATTR_GUARD_OFF) as *mut usize) = 4096;
    let _ = (Ordering::SeqCst, AtomicUsize::new(0));
    0
}
