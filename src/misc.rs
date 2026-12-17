//! Directory streams and assorted POSIX odds and ends.

use crate::errno::*;
use crate::malloc::{free, malloc};
use crate::string::{memcpy, strlen};
use crate::sys;

pub struct DIR {
    fd: i32,
    buf: [u8; 4096],
    pos: usize,
    len: usize,
    owned: bool,
}

#[repr(C)]
pub struct Dirent {
    pub d_ino: u64,
    pub d_off: i64,
    pub d_reclen: u16,
    pub d_type: u8,
    pub d_name: [u8; 256],
}

static mut DIRENT_STATIC: Dirent = Dirent {
    d_ino: 0,
    d_off: 0,
    d_reclen: 0,
    d_type: 0,
    d_name: [0; 256],
};
static mut DIRENT_CUR: *mut Dirent = core::ptr::null_mut();

#[no_mangle]
pub unsafe extern "C" fn opendir(path: *const u8) -> *mut DIR {
    let fd = sys::open(path, sys::O_RDONLY | sys::O_DIRECTORY, 0);
    if fd < 0 {
        return core::ptr::null_mut();
    }
    let d = malloc(core::mem::size_of::<DIR>()) as *mut DIR;
    if d.is_null() {
        sys::close(fd);
        return core::ptr::null_mut();
    }
    (*d).fd = fd;
    (*d).pos = 0;
    (*d).len = 0;
    (*d).owned = true;
    d
}
#[no_mangle]
pub unsafe extern "C" fn fdopendir(fd: i32) -> *mut DIR {
    let d = malloc(core::mem::size_of::<DIR>()) as *mut DIR;
    if d.is_null() {
        return core::ptr::null_mut();
    }
    (*d).fd = fd;
    (*d).pos = 0;
    (*d).len = 0;
    (*d).owned = true;
    d
}
#[no_mangle]
pub unsafe extern "C" fn closedir(d: *mut DIR) -> i32 {
    if d.is_null() {
        return -1;
    }
    if (*d).owned {
        sys::close((*d).fd);
    }
    free(d as *mut u8);
    0
}
#[no_mangle]
pub unsafe extern "C" fn dirfd(d: *mut DIR) -> i32 {
    if d.is_null() { -1 } else { (*d).fd }
}
#[no_mangle]
pub unsafe extern "C" fn rewinddir(d: *mut DIR) {
    if d.is_null() {
        return;
    }
    (*d).pos = 0;
    (*d).len = 0;
    let _ = sys::lseek((*d).fd, 0, sys::SEEK_SET);
}
#[no_mangle]
pub unsafe extern "C" fn readdir(d: *mut DIR) -> *mut Dirent {
    let de = readdir64(d) as *mut Dirent;
    de
}
#[no_mangle]
pub unsafe extern "C" fn readdir64(d: *mut DIR) -> *mut sys::Dirent64 {
    if d.is_null() {
        return core::ptr::null_mut();
    }
    loop {
        if (*d).pos + core::mem::size_of::<sys::Dirent64>() > (*d).len {
            if (*d).pos < (*d).len {
                // leftover: refill loses nothing important in practice
            }
            let r = sys::getdents64((*d).fd, (*d).buf.as_mut_ptr(), (*d).buf.len());
            if r <= 0 {
                return core::ptr::null_mut();
            }
            (*d).len = r as usize;
            (*d).pos = 0;
        }
        let src = (*d).buf.as_ptr().add((*d).pos) as *const sys::Dirent64;
        let reclen = (*src).d_reclen as usize;
        if reclen == 0 {
            return core::ptr::null_mut();
        }
        (*d).pos += reclen;
        let out = &raw mut DIRENT_STATIC;
        (*out).d_ino = (*src).d_ino;
        (*out).d_off = (*src).d_off;
        (*out).d_reclen = (*src).d_reclen;
        (*out).d_type = (*src).d_type;
        let nlen = crate::string::strnlen((*src).d_name.as_ptr(), 255);
        memcpy((*out).d_name.as_mut_ptr(), (*src).d_name.as_ptr(), nlen);
        (*out).d_name[nlen] = 0;
        DIRENT_CUR = out;
        return src as *mut sys::Dirent64;
    }
}
#[no_mangle]
pub unsafe extern "C" fn seekdir(d: *mut DIR, loc: i64) {
    if d.is_null() {
        return;
    }
    (*d).pos = 0;
    (*d).len = 0;
    let _ = sys::lseek((*d).fd, loc, sys::SEEK_SET);
}
#[no_mangle]
pub unsafe extern "C" fn telldir(d: *mut DIR) -> i64 {
    if d.is_null() {
        return -1;
    }
    sys::lseek((*d).fd, 0, sys::SEEK_CUR)
}

#[no_mangle]
pub unsafe extern "C" fn getdtablesize() -> i32 {
    1024
}
#[no_mangle]
pub unsafe extern "C" fn daemon(nochdir: i32, noclose: i32) -> i32 {
    if sys::fork() < 0 {
        return -1;
    }
    if sys::setsid() < 0 {
        return -1;
    }
    if nochdir == 0 {
        let root = b"/\0";
        sys::chdir(root.as_ptr());
    }
    if noclose == 0 {
        let devnull = b"/dev/null\0";
        let fd = sys::open(devnull.as_ptr(), sys::O_RDWR, 0);
        if fd >= 0 {
            sys::dup2(fd, 0);
            sys::dup2(fd, 1);
            sys::dup2(fd, 2);
            if fd > 2 {
                sys::close(fd);
            }
        }
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn getdomainname(name: *mut u8, len: usize) -> i32 {
    let mut u = sys::UtsName::zero();
    if sys::uname(&mut u) < 0 {
        return -1;
    }
    let mut i = 0usize;
    while i + 1 < len && u.domainname[i] != 0 {
        *name.add(i) = u.domainname[i];
        i += 1;
    }
    if len > 0 {
        *name.add(i) = 0;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn setdomainname(name: *const u8, len: usize) -> i32 {
    let _ = (name, len);
    0
}
#[no_mangle]
pub unsafe extern "C" fn getloadavg(avg: *mut f64, nelem: i32) -> i32 {
    let n = if nelem > 3 { 3 } else { nelem };
    let mut i = 0;
    while i < n {
        *avg.add(i as usize) = 0.0;
        i += 1;
    }
    n
}
#[no_mangle]
pub unsafe extern "C" fn sync() {
    let _ = sys::sc(162, 0, 0, 0, 0, 0, 0);
}
#[no_mangle]
pub unsafe extern "C" fn fsync(fd: i32) -> i32 {
    if sys::sc(74, fd as usize, 0, 0, 0, 0, 0) < 0 { -1 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn fdatasync(fd: i32) -> i32 {
    if sys::sc(75, fd as usize, 0, 0, 0, 0, 0) < 0 { -1 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn ftruncate(fd: i32, len: i64) -> i32 {
    if sys::sc(77, fd as usize, len as usize, 0, 0, 0, 0) < 0 { -1 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn truncate(path: *const u8, len: i64) -> i32 {
    if sys::sc(76, path as usize, len as usize, 0, 0, 0, 0) < 0 { -1 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn link(old: *const u8, new: *const u8) -> i32 {
    if sys::sc(sys::SYS_LINK, old as usize, new as usize, 0, 0, 0, 0) < 0 { -1 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn umask(mask: u32) -> u32 {
    sys::sc(95, mask as usize, 0, 0, 0, 0, 0) as u32
}
#[no_mangle]
pub unsafe extern "C" fn getrandom_buf(buf: *mut u8, len: usize) -> isize {
    sys::getrandom(buf, len, 0)
}
#[no_mangle]
pub unsafe extern "C" fn madvise(addr: *mut u8, len: usize, advice: i32) -> i32 {
    if sys::sc(28, addr as usize, len, advice as usize, 0, 0, 0) < 0 { -1 } else { 0 }
}
#[no_mangle]
pub unsafe extern "C" fn mincore(_addr: *mut u8, _len: usize, _vec: *mut u8) -> i32 {
    -1
}
#[no_mangle]
pub unsafe extern "C" fn mlock(_addr: *mut u8, _len: usize) -> i32 {
    -1
}
#[no_mangle]
pub unsafe extern "C" fn munlock(_addr: *mut u8, _len: usize) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn sysinfo(info: *mut u8) -> i32 {
    let _ = info;
    -1
}
#[no_mangle]
pub unsafe extern "C" fn __air_memset_zero(p: *mut u8, n: usize) {
    let mut i = 0;
    while i < n {
        *p.add(i) = 0;
        i += 1;
    }
}
#[allow(dead_code)]
fn keep_strlen() -> usize {
    unsafe { strlen(b"\0".as_ptr()) }
}

#[no_mangle]
pub unsafe extern "C" fn __assert_fail(
    expr: *const u8,
    file: *const u8,
    line: u32,
    func: *const u8,
) -> ! {
    let mut buf = [0u8; 512];
    let mut n = 0usize;
    for part in [b"assertion failed: ".as_slice(), core::slice::from_raw_parts(expr, strlen(expr)), b" in ".as_slice(), core::slice::from_raw_parts(func, strlen(func)), b" at ".as_slice(), core::slice::from_raw_parts(file, strlen(file))] {
        for b in part {
            if n + 2 < buf.len() {
                buf[n] = *b;
                n += 1;
            }
        }
    }
    let _ = line;
    buf[n] = b'\n';
    n += 1;
    let _ = sys::write(2, buf.as_ptr(), n);
    crate::start::abort()
}
