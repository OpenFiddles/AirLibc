//! errno: per-thread error number without TLS setup.
//!
//! AirLibc does not depend on an ELF TLS block. Each thread is keyed by its
//! kernel tid and gets its own slot in a small fixed table.

use core::sync::atomic::{AtomicI32, AtomicU32, Ordering};

pub const EPERM: i32 = 1;
pub const ENOENT: i32 = 2;
pub const ESRCH: i32 = 3;
pub const EINTR: i32 = 4;
pub const EIO: i32 = 5;
pub const ENXIO: i32 = 6;
pub const E2BIG: i32 = 7;
pub const ENOEXEC: i32 = 8;
pub const EBADF: i32 = 9;
pub const ECHILD: i32 = 10;
pub const EAGAIN: i32 = 11;
pub const ENOMEM: i32 = 12;
pub const EACCES: i32 = 13;
pub const EFAULT: i32 = 14;
pub const EBUSY: i32 = 16;
pub const EEXIST: i32 = 17;
pub const EXDEV: i32 = 18;
pub const ENODEV: i32 = 19;
pub const ENOTDIR: i32 = 20;
pub const EISDIR: i32 = 21;
pub const EINVAL: i32 = 22;
pub const ENFILE: i32 = 23;
pub const EMFILE: i32 = 24;
pub const ENOTTY: i32 = 25;
pub const EFBIG: i32 = 27;
pub const ENOSPC: i32 = 28;
pub const ESPIPE: i32 = 29;
pub const EROFS: i32 = 30;
pub const EPIPE: i32 = 32;
pub const EDOM: i32 = 33;
pub const ERANGE: i32 = 34;
pub const ENAMETOOLONG: i32 = 36;
pub const ENOSYS: i32 = 38;
pub const ENOTEMPTY: i32 = 39;
pub const ELOOP: i32 = 40;
pub const ENOTSOCK: i32 = 88;
pub const EDESTADDRREQ: i32 = 89;
pub const EMSGSIZE: i32 = 90;
pub const EPROTOTYPE: i32 = 91;
pub const ENOPROTOOPT: i32 = 92;
pub const EPROTONOSUPPORT: i32 = 93;
pub const EOPNOTSUPP: i32 = 95;
pub const EAFNOSUPPORT: i32 = 97;
pub const EADDRINUSE: i32 = 98;
pub const EADDRNOTAVAIL: i32 = 99;
pub const ENETDOWN: i32 = 100;
pub const ENETUNREACH: i32 = 101;
pub const ECONNABORTED: i32 = 103;
pub const ECONNRESET: i32 = 104;
pub const ENOBUFS: i32 = 105;
pub const EISCONN: i32 = 106;
pub const ENOTCONN: i32 = 107;
pub const ETIMEDOUT: i32 = 110;
pub const ECONNREFUSED: i32 = 111;
pub const EHOSTUNREACH: i32 = 113;
pub const EALREADY: i32 = 114;
pub const EINPROGRESS: i32 = 115;
pub const EDQUOT: i32 = 122;

const SLOTS: usize = 64;

struct Slot {
    tid: AtomicU32,
    err: AtomicI32,
}

#[allow(clippy::declare_interior_mutable_const)]
const EMPTY: Slot = Slot {
    tid: AtomicU32::new(0),
    err: AtomicI32::new(0),
};

static SLOTS_TABLE: [Slot; SLOTS] = [EMPTY; SLOTS];

unsafe fn slot() -> &'static Slot {
    let tid = crate::sys::gettid_raw() as u32;
    let start = (tid as usize) % SLOTS;
    for i in 0..SLOTS {
        let s = &SLOTS_TABLE[(start + i) % SLOTS];
        let cur = s.tid.load(Ordering::Relaxed);
        if cur == tid {
            return s;
        }
        if cur == 0
            && s.tid
                .compare_exchange(0, tid, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
        {
            return s;
        }
    }
    &SLOTS_TABLE[start]
}

pub unsafe fn set_errno(v: i32) {
    slot().err.store(v, Ordering::Relaxed);
}

pub fn get_errno() -> i32 {
    unsafe { slot().err.load(Ordering::Relaxed) }
}

#[no_mangle]
pub extern "C" fn __errno_location() -> *mut i32 {
    unsafe { &slot().err as *const AtomicI32 as *mut i32 }
}

#[no_mangle]
pub extern "C" fn __errno() -> *mut i32 {
    __errno_location()
}

#[no_mangle]
pub extern "C" fn strerror(errnum: i32) -> *const u8 {
    let s: &'static [u8] = match errnum {
        0 => b"Success\0",
        1 => b"Operation not permitted\0",
        2 => b"No such file or directory\0",
        3 => b"No such process\0",
        4 => b"Interrupted system call\0",
        5 => b"Input/output error\0",
        6 => b"No such device or address\0",
        7 => b"Argument list too long\0",
        8 => b"Exec format error\0",
        9 => b"Bad file descriptor\0",
        10 => b"No child processes\0",
        11 => b"Resource temporarily unavailable\0",
        12 => b"Cannot allocate memory\0",
        13 => b"Permission denied\0",
        14 => b"Bad address\0",
        16 => b"Device or resource busy\0",
        17 => b"File exists\0",
        18 => b"Invalid cross-device link\0",
        19 => b"No such device\0",
        20 => b"Not a directory\0",
        21 => b"Is a directory\0",
        22 => b"Invalid argument\0",
        23 => b"Too many open files in system\0",
        24 => b"Too many open files\0",
        25 => b"Inappropriate ioctl for device\0",
        27 => b"File too large\0",
        28 => b"No space left on device\0",
        29 => b"Illegal seek\0",
        30 => b"Read-only file system\0",
        32 => b"Broken pipe\0",
        33 => b"Numerical argument out of domain\0",
        34 => b"Numerical result out of range\0",
        36 => b"File name too long\0",
        38 => b"Function not implemented\0",
        39 => b"Directory not empty\0",
        40 => b"Too many levels of symbolic links\0",
        88 => b"Socket operation on non-socket\0",
        95 => b"Operation not supported\0",
        98 => b"Address already in use\0",
        101 => b"Network is unreachable\0",
        104 => b"Connection reset by peer\0",
        107 => b"Transport endpoint is not connected\0",
        110 => b"Connection timed out\0",
        111 => b"Connection refused\0",
        115 => b"Operation now in progress\0",
        _ => b"Unknown error\0",
    };
    s.as_ptr()
}

#[no_mangle]
pub extern "C" fn strerror_r(errnum: i32, buf: *mut u8, buflen: usize) -> *mut u8 {
    if buf.is_null() || buflen == 0 {
        return buf;
    }
    let msg = strerror(errnum);
    let mut i = 0usize;
    unsafe {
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
    buf
}

#[no_mangle]
pub extern "C" fn perror(s: *const u8) {
    let mut out = [0u8; 512];
    let mut n = 0usize;
    unsafe {
        if !s.is_null() {
            let mut i = 0usize;
            while *s.add(i) != 0 && n < 400 {
                out[n] = *s.add(i);
                n += 1;
                i += 1;
            }
            out[n] = b':';
            n += 1;
            out[n] = b' ';
            n += 1;
        }
        let msg = strerror(get_errno());
        let mut i = 0usize;
        while *msg.add(i) != 0 && n < 500 {
            out[n] = *msg.add(i);
            n += 1;
            i += 1;
        }
        out[n] = b'\n';
        n += 1;
        crate::sys::write(2, out.as_ptr(), n);
    }
}
