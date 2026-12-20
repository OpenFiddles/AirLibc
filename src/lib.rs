//! AirLibc: the Rust C runtime and libc replacement for FlairiumOS.
//!
//! Pure Rust (`#![no_std]`), no musl, no glibc, no C source. The crate builds
//! into `libairlibc.a` and provides the C ABI symbols that C programs and C
//! libraries need: startup code, Linux syscall wrappers, malloc/free, string
//! and memory functions, stdio and the printf family, math, time, locale,
//! pthreads, dlopen and an ELF dynamic loader, sockets and DNS.

#![no_std]
#![allow(non_camel_case_types)]
#![allow(clippy::missing_safety_doc)]

use core::panic::PanicInfo;

#[path = "errno.rs"]
pub mod errno;
#[path = "sys.rs"]
pub mod sys;
#[path = "start.rs"]
pub mod start;
#[path = "string.rs"]
pub mod string;
#[path = "malloc.rs"]
pub mod malloc;
#[path = "ctype.rs"]
pub mod ctype;
#[path = "stdlib.rs"]
pub mod stdlib;
#[path = "printf.rs"]
pub mod printf;
#[path = "stdio.rs"]
pub mod stdio;
#[path = "math.rs"]
pub mod math;
#[path = "time.rs"]
pub mod time;
#[path = "locale.rs"]
pub mod locale;
#[path = "pthread.rs"]
pub mod pthread;
#[path = "dl.rs"]
pub mod dl;
#[path = "net.rs"]
pub mod net;
#[path = "misc.rs"]
pub mod misc;
#[path = "stdcompat.rs"]
pub mod stdcompat;
#[path = "stdcompat2.rs"]
pub mod stdcompat2;

// Under `cargo test` the std test harness provides panic_impl; defining
// ours too is a duplicate-lang-item error (E0152), so gate it out there.
#[cfg(not(test))]
#[panic_handler]
fn panic(_info: &PanicInfo) -> ! {
    unsafe {
        crate::sys::write(2, b"airlibc: panic\n".as_ptr(), 15);
        crate::sys::exit_group(134)
    }
}

#[cfg(not(test))]
#[no_mangle]
pub extern "C" fn rust_eh_personality() {}

#[no_mangle]
pub extern "C" fn __airlibc_panic() -> ! {
    unsafe { crate::sys::exit_group(134) }
}

static mut THINGS_INITED: bool = false;

/// One-time library setup called from `__airlibc_enter` before main.
pub unsafe fn __air_things_init() {
    if THINGS_INITED {
        return;
    }
    THINGS_INITED = true;
    crate::pthread::__air_pthread_init();
    crate::dl::__air_dl_init();
}

/// Shared-library constructor: initialise libc state before any user
/// constructors run under ld-airlibc.so. Idempotent with __airlibc_enter.
extern "C" fn __airlibc_shared_init() {
    unsafe {
        crate::__air_things_init();
        crate::stdio::__air_stdio_init();
    }
}

#[used]
#[link_section = ".init_array"]
static AIRLIBC_INIT_ARRAY: extern "C" fn() = __airlibc_shared_init;
