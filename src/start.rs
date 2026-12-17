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
    // Keep the simple atexit path; on_exit callbacks with arguments are rare
    // and are not needed by the C library surface yet.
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
        // SIGABRT = 6
        sys::kill(sys::getpid(), 6);
        sys::exit_group(134)
    }
}

extern "C" {
    fn __init_array_start();
    fn __init_array_end();
}

#[no_mangle]
pub unsafe extern "C" fn __airlibc_enter(
    main: MainFn,
    argc: i32,
    argv: *const *const u8,
    envp: *const *const u8,
) -> ! {
    environ = envp as *mut *const u8;
    crate::__air_things_init();
    crate::stdio::__air_stdio_init();

    // C constructors registered by the linker in .init_array.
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
