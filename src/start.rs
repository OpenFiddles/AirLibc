//! Program startup and exit: `__airlibc_enter` is called from crt1.o.

use crate::errno::*;
use crate::sys;

pub type MainFn = extern "C" fn(i32, *const *const u8, *const *const u8) -> i32;

#[no_mangle]
pub static mut environ: *mut *const u8 = core::ptr::null_mut();

static mut EXIT_FUNCS: [Option<extern "C" fn()>; 64] = [None; 64];
static mut EXIT_COUNT: usize = 0;

#[no_mangle]
pub extern "C" fn atexit(func: Option<extern "C" fn()>) -> i32 {
    unsafe {
        if EXIT_COUNT >= EXIT_FUNCS.len() {
            return -1;
        }
        EXIT_FUNCS[EXIT_COUNT] = func;
        EXIT_COUNT += 1;
        0
    }
}

#[no_mangle]
pub extern "C" fn __cxa_atexit(func: Option<extern "C" fn()>, _arg: *mut u8, _dso: *mut u8) -> i32 {
    atexit(func)
}

#[no_mangle]
pub extern "C" fn on_exit(func: Option<extern "C" fn(i32, *mut u8)>, _arg: *mut u8) -> i32 {
    let _ = func;
    -1
}

pub unsafe fn run_exit_funcs() {
    while EXIT_COUNT > 0 {
        EXIT_COUNT -= 1;
        if let Some(f) = EXIT_FUNCS[EXIT_COUNT] {
            f();
        }
    }
}

#[no_mangle]
pub extern "C" fn exit(code: i32) -> ! {
    unsafe {
        crate::stdio::__air_stdio_flush_all();
        run_exit_funcs();
        sys::exit_group(code)
    }
}

#[no_mangle]
pub extern "C" fn abort() -> ! {
    unsafe {
        sys::kill(sys::getpid(), 6);
        sys::exit_group(134)
    }
}

extern "C" {
    fn __init_array_start();
    fn __init_array_end();
}

#[repr(C)]
struct TlsPhdr {
    p_type: u32,
    p_flags: u32,
    p_offset: u64,
    p_vaddr: u64,
    p_paddr: u64,
    p_filesz: u64,
    p_memsz: u64,
    p_align: u64,
}

/// Set up the static TLS block and the x86_64 thread pointer (FS base) so
/// Rust `std` and other code that uses `%fs:` thread-local storage works.
unsafe fn init_tls() {
    let phdr = crate::stdcompat::getauxval(3) as *const TlsPhdr;
    let phnum = crate::stdcompat::getauxval(5) as usize;
    let phent = crate::stdcompat::getauxval(4) as usize;
    if phdr.is_null() || phent == 0 {
        return;
    }
    let mut tls: *const TlsPhdr = core::ptr::null();
    for i in 0..phnum {
        let p = (phdr as *const u8).add(i * phent) as *const TlsPhdr;
        if (*p).p_type == 7 {
            tls = p;
            break;
        }
    }
    if tls.is_null() || (*tls).p_memsz == 0 {
        return;
    }
    let memsz = ((*tls).p_memsz as usize + 15) & !15usize;
    let tcb_size = 128usize;
    let total = memsz + tcb_size;
    let block = sys::mmap(
        core::ptr::null_mut(),
        total,
        sys::PROT_READ | sys::PROT_WRITE,
        sys::MAP_PRIVATE | sys::MAP_ANONYMOUS,
        -1,
        0,
    );
    if block == sys::MAP_FAILED {
        return;
    }
    core::ptr::write_bytes(block, 0, total);
    core::ptr::copy_nonoverlapping((*tls).p_vaddr as *const u8, block, (*tls).p_filesz as usize);
    let tcb = block.add(memsz);
    *(tcb as *mut usize) = tcb as usize;
    let _ = sys::sc(158, 0x1002, tcb as usize, 0, 0, 0, 0);
}

#[no_mangle]
pub unsafe extern "C" fn __airlibc_enter(
    main: MainFn,
    argc: i32,
    argv: *const *const u8,
    envp: *const *const u8,
) -> ! {
    environ = envp as *mut *const u8;
    crate::stdcompat::init_auxv(envp);
    init_tls();
    crate::__air_things_init();
    crate::stdio::__air_stdio_init();

    let mut p = __init_array_start as usize;
    let end = __init_array_end as usize;
    while p < end {
        let f = *(p as *const extern "C" fn());
        f();
        p += core::mem::size_of::<usize>();
    }

    let code = main(argc, argv, envp);
    exit(code)
}

/// Entry used by crt1_dyn.o for dynamically linked programs. The dynamic
/// linker already ran constructors and set up TLS; this only finishes libc
/// initialisation and calls `main`.
#[no_mangle]
pub unsafe extern "C" fn __airlibc_enter_dyn(
    main: MainFn,
    argc: i32,
    argv: *const *const u8,
    envp: *const *const u8,
) -> ! {
    environ = envp as *mut *const u8;
    crate::stdcompat::init_auxv(envp);
    crate::__air_things_init();
    crate::stdio::__air_stdio_init();

    let code = main(argc, argv, envp);
    exit(code)
}
