//! More libc compatibility symbols used by Rust `std` (glibc ABI names).
//! Real implementations over the Linux x86_64 syscall ABI.

use crate::errno::*;
use crate::sys;
use crate::sys::sc;

#[inline]
unsafe fn cvt(r: isize) -> i32 {
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r as i32
    }
}

#[no_mangle]
pub extern "C" fn gnu_get_libc_version() -> *const u8 {
    b"airlibc 0.1\0".as_ptr()
}

#[no_mangle]
pub extern "C" fn __res_init() -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn clock_nanosleep(clk: i32, flags: i32, req: *const sys::Timespec, rem: *mut sys::Timespec) -> i32 {
    let r = sc(230, clk as usize, flags as usize, req as usize, rem as usize, 0, 0);
    if r > 0 {
        crate::errno::set_errno(r as i32);
    }
    if r < 0 { (-r) as i32 } else { r as i32 }
}

#[no_mangle]
pub unsafe extern "C" fn fchmodat(dirfd: i32, path: *const u8, mode: u32, flags: i32) -> i32 {
    cvt(sc(268, dirfd as usize, path as usize, mode as usize, flags as usize, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn flock(fd: i32, op: i32) -> i32 {
    cvt(sc(73, fd as usize, op as usize, 0, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn ftruncate64(fd: i32, len: i64) -> i32 {
    cvt(sc(77, fd as usize, len as usize, 0, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn futimens(fd: i32, times: *const sys::Timespec) -> i32 {
    cvt(sc(280, fd as usize, 0, times as usize, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn killpg(pgrp: i32, sig: i32) -> i32 {
    sys::kill(-pgrp, sig)
}

#[no_mangle]
pub unsafe extern "C" fn linkat(olddirfd: i32, oldpath: *const u8, newdirfd: i32, newpath: *const u8, flags: i32) -> i32 {
    cvt(sc(265, olddirfd as usize, oldpath as usize, newdirfd as usize, newpath as usize, flags as usize, 0))
}

#[no_mangle]
pub unsafe extern "C" fn mkdirat(dirfd: i32, path: *const u8, mode: u32) -> i32 {
    cvt(sc(258, dirfd as usize, path as usize, mode as usize, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn mkfifo(path: *const u8, mode: u32) -> i32 {
    // mknod(path, mode | S_IFIFO, 0)
    cvt(sc(133, path as usize, (mode | 0o010000) as usize, 0, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn openat64(dirfd: i32, path: *const u8, flags: i32, mode: u32) -> i32 {
    sys::openat(dirfd, path, flags, mode)
}

#[no_mangle]
pub unsafe extern "C" fn pipe2(fds: *mut i32, flags: i32) -> i32 {
    cvt(sc(293, fds as usize, flags as usize, 0, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn pread64(fd: i32, buf: *mut u8, count: usize, off: i64) -> isize {
    let r = sc(17, fd as usize, buf as usize, count, off as usize, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn pwrite64(fd: i32, buf: *const u8, count: usize, off: i64) -> isize {
    let r = sc(18, fd as usize, buf as usize, count, off as usize, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn readv(fd: i32, iov: *const u8, cnt: i32) -> isize {
    let r = sc(19, fd as usize, iov as usize, cnt as usize, 0, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn preadv(fd: i32, iov: *const u8, cnt: i32, off: i64) -> isize {
    let r = sc(295, fd as usize, iov as usize, cnt as usize, off as usize, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn pwritev(fd: i32, iov: *const u8, cnt: i32, off: i64) -> isize {
    let r = sc(296, fd as usize, iov as usize, cnt as usize, off as usize, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn recvmsg(fd: i32, msg: *mut u8, flags: i32) -> isize {
    let r = sc(47, fd as usize, msg as usize, flags as usize, 0, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn sendmsg(fd: i32, msg: *const u8, flags: i32) -> isize {
    let r = sc(46, fd as usize, msg as usize, flags as usize, 0, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn renameat(olddirfd: i32, old: *const u8, newdirfd: i32, new: *const u8) -> i32 {
    cvt(sc(264, olddirfd as usize, old as usize, newdirfd as usize, new as usize, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn sched_getaffinity(pid: i32, cpusetsize: usize, mask: *mut u8) -> i32 {
    cvt(sc(204, pid as usize, cpusetsize, mask as usize, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn sendfile64(out_fd: i32, in_fd: i32, offset: *mut i64, count: usize) -> isize {
    let r = sc(40, out_fd as usize, in_fd as usize, offset as usize, count, 0, 0);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn setgroups(size: usize, list: *const u32) -> i32 {
    cvt(sc(116, size, list as usize, 0, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn splice(fd_in: i32, off_in: *mut i64, fd_out: i32, off_out: *mut i64, len: usize, flags: u32) -> isize {
    let r = sc(275, fd_in as usize, off_in as usize, fd_out as usize, off_out as usize, len, flags as usize);
    if r < 0 && r > -4096 {
        crate::errno::set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

#[no_mangle]
pub unsafe extern "C" fn unlinkat(dirfd: i32, path: *const u8, flags: i32) -> i32 {
    cvt(sc(263, dirfd as usize, path as usize, flags as usize, 0, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn utimensat(dirfd: i32, path: *const u8, times: *const sys::Timespec, flags: i32) -> i32 {
    cvt(sc(280, dirfd as usize, path as usize, times as usize, flags as usize, 0, 0))
}

#[no_mangle]
pub unsafe extern "C" fn waitid(idtype: i32, id: i32, infop: *mut u8, options: i32, ru: *mut u8) -> i32 {
    cvt(sc(247, idtype as usize, id as usize, infop as usize, options as usize, ru as usize, 0))
}

// ---- getpwuid_r -------------------------------------------------------------

#[repr(C)]
pub struct Passwd {
    pub pw_name: *mut u8,
    pub pw_passwd: *mut u8,
    pub pw_uid: u32,
    pub pw_gid: u32,
    pub pw_gecos: *mut u8,
    pub pw_dir: *mut u8,
    pub pw_shell: *mut u8,
}

unsafe fn copy_field(dst: &mut *mut u8, buf: *mut u8, cap: usize, used: &mut usize, src: &[u8]) -> bool {
    let need = src.len() + 1;
    if *used + need > cap {
        return false;
    }
    let p = buf.add(*used);
    crate::string::memcpy(p, src.as_ptr(), src.len());
    *p.add(src.len()) = 0;
    *used += need;
    *dst = p;
    true
}

unsafe fn parse_u32(s: &[u8]) -> u32 {
    let mut v = 0u32;
    let mut i = 0usize;
    while i < s.len() && s[i] >= b'0' && s[i] <= b'9' {
        v = v.wrapping_mul(10).wrapping_add((s[i] - b'0') as u32);
        i += 1;
    }
    v
}

unsafe fn split_colon<'a>(line: &'a [u8]) -> [&'a [u8]; 7] {
    let mut out: [&[u8]; 7] = [&[]; 7];
    let mut idx = 0usize;
    let mut start = 0usize;
    let mut i = 0usize;
    while i < line.len() && idx < 6 {
        if line[i] == b':' {
            out[idx] = &line[start..i];
            idx += 1;
            start = i + 1;
        }
        i += 1;
    }
    if idx < 7 {
        out[idx] = &line[start..];
    }
    out
}

#[no_mangle]
pub unsafe extern "C" fn getpwuid_r(
    uid: u32,
    pwd: *mut Passwd,
    buf: *mut u8,
    buflen: usize,
    result: *mut *mut Passwd,
) -> i32 {
    if !result.is_null() {
        *result = core::ptr::null_mut();
    }
    if pwd.is_null() || buf.is_null() || result.is_null() {
        return EINVAL;
    }
    let fd = sys::open(b"/etc/passwd\0".as_ptr(), sys::O_RDONLY, 0);
    if fd < 0 {
        return 0;
    }
    let mut data = [0u8; 2048];
    let mut total = 0usize;
    loop {
        if total >= data.len() {
            break;
        }
        let r = sys::read(fd, data.as_mut_ptr().add(total), data.len() - total);
        if r <= 0 {
            break;
        }
        total += r as usize;
    }
    sys::close(fd);
    let mut pos = 0usize;
    while pos < total {
        let mut end = pos;
        while end < total && data[end] != b'\n' {
            end += 1;
        }
        let line = &data[pos..end];
        pos = if end < total { end + 1 } else { end };
        if line.is_empty() || line[0] == b'#' {
            continue;
        }
        let f = split_colon(line);
        if parse_u32(f[2]) != uid {
            continue;
        }
        let mut used = 0usize;
        let mut p = Passwd {
            pw_name: core::ptr::null_mut(),
            pw_passwd: core::ptr::null_mut(),
            pw_uid: uid,
            pw_gid: parse_u32(f[3]),
            pw_gecos: core::ptr::null_mut(),
            pw_dir: core::ptr::null_mut(),
            pw_shell: core::ptr::null_mut(),
        };
        let ok = copy_field(&mut p.pw_name, buf, buflen, &mut used, f[0])
            && copy_field(&mut p.pw_passwd, buf, buflen, &mut used, f[1])
            && copy_field(&mut p.pw_gecos, buf, buflen, &mut used, f[4])
            && copy_field(&mut p.pw_dir, buf, buflen, &mut used, f[5])
            && copy_field(&mut p.pw_shell, buf, buflen, &mut used, f[6]);
        if !ok {
            return ERANGE;
        }
        *pwd = p;
        *result = pwd;
        return 0;
    }
    0
}

// ---- posix_spawn ------------------------------------------------------------

const MAX_ACTIONS: usize = 4;
const ACT_DUP2: i8 = 1;

#[repr(C)]
pub struct PosixSpawnFileActions {
    pub count: i32,
    pub kind: [i8; MAX_ACTIONS],
    pub fd: [i32; MAX_ACTIONS],
    pub newfd: [i32; MAX_ACTIONS],
}

#[repr(C)]
pub struct PosixSpawnAttr {
    pub flags: i32,
    pub pgroup: i32,
    pub sigdefault: [u64; 2],
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawn_file_actions_init(act: *mut PosixSpawnFileActions) -> i32 {
    if act.is_null() {
        return EINVAL;
    }
    (*act).count = 0;
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawn_file_actions_destroy(act: *mut PosixSpawnFileActions) -> i32 {
    if !act.is_null() {
        (*act).count = 0;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawn_file_actions_adddup2(act: *mut PosixSpawnFileActions, fd: i32, newfd: i32) -> i32 {
    if act.is_null() {
        return EINVAL;
    }
    let n = (*act).count as usize;
    if n >= MAX_ACTIONS {
        return EAGAIN;
    }
    (*act).kind[n] = ACT_DUP2;
    (*act).fd[n] = fd;
    (*act).newfd[n] = newfd;
    (*act).count += 1;
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_init(attr: *mut PosixSpawnAttr) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).flags = 0;
    (*attr).pgroup = 0;
    (*attr).sigdefault = [0; 2];
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_destroy(_attr: *mut PosixSpawnAttr) -> i32 {
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setflags(attr: *mut PosixSpawnAttr, flags: i16) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).flags = flags as i32;
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setpgroup(attr: *mut PosixSpawnAttr, pgroup: i32) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    (*attr).pgroup = pgroup;
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnattr_setsigdefault(attr: *mut PosixSpawnAttr, set: *const u64) -> i32 {
    if attr.is_null() {
        return EINVAL;
    }
    if !set.is_null() {
        let mut i = 0;
        while i < 2 {
            (*attr).sigdefault[i] = *set.add(i);
            i += 1;
        }
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn posix_spawnp(
    pid: *mut i32,
    file: *const u8,
    actions: *const PosixSpawnFileActions,
    attrs: *const PosixSpawnAttr,
    argv: *const *const u8,
    envp: *const *const u8,
) -> i32 {
    if pid.is_null() || file.is_null() {
        return EINVAL;
    }
    let p = sys::fork();
    if p < 0 {
        return crate::errno::get_errno();
    }
    if p == 0 {
        if !actions.is_null() {
            let n = (*actions).count as usize;
            let mut i = 0usize;
            while i < n && i < MAX_ACTIONS {
                if (*actions).kind[i] == ACT_DUP2 {
                    let old = (*actions).fd[i];
                    let new = (*actions).newfd[i];
                    if old != new {
                        if sys::dup2(old, new) < 0 {
                            sys::exit_group(127);
                        }
                    }
                }
                i += 1;
            }
        }
        if !attrs.is_null() && ((*attrs).flags & 0x02) != 0 {
            let _ = sys::setpgid(0, (*attrs).pgroup);
        }
        sys::execvp(file, argv);
        let _ = envp;
        sys::exit_group(127);
    }
    *pid = p;
    0
}
