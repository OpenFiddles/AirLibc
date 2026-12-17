//! Linux x86_64 syscall layer for AirLibc.
//!
//! Every wrapper returns the C convention: the result on success, or -1 with
//! errno set on failure. Raw numbers go through `sc`.

use crate::errno::*;
use core::arch::asm;

pub const O_RDONLY: i32 = 0;
pub const O_WRONLY: i32 = 1;
pub const O_RDWR: i32 = 2;
pub const O_CREAT: i32 = 0o100;
pub const O_EXCL: i32 = 0o200;
pub const O_TRUNC: i32 = 0o1000;
pub const O_APPEND: i32 = 0o2000;
pub const O_NONBLOCK: i32 = 0o4000;
pub const O_CLOEXEC: i32 = 0o2000000;
pub const O_DIRECTORY: i32 = 0o200000;

pub const SEEK_SET: i32 = 0;
pub const SEEK_CUR: i32 = 1;
pub const SEEK_END: i32 = 2;

pub const PROT_READ: i32 = 1;
pub const PROT_WRITE: i32 = 2;
pub const PROT_EXEC: i32 = 4;
pub const MAP_PRIVATE: i32 = 0x02;
pub const MAP_SHARED: i32 = 0x01;
pub const MAP_ANONYMOUS: i32 = 0x20;
pub const MAP_FIXED: i32 = 0x10;
pub const MAP_FAILED: *mut u8 = usize::MAX as *mut u8;

pub const AT_FDCWD: i32 = -100;

pub const S_IFMT: u32 = 0o170000;
pub const S_IFDIR: u32 = 0o040000;
pub const S_IFCHR: u32 = 0o020000;
pub const S_IFBLK: u32 = 0o060000;
pub const S_IFREG: u32 = 0o100000;
pub const S_IFIFO: u32 = 0o010000;
pub const S_IFLNK: u32 = 0o120000;
pub const S_IFSOCK: u32 = 0o140000;

pub const DT_UNKNOWN: u8 = 0;
pub const DT_FIFO: u8 = 1;
pub const DT_CHR: u8 = 2;
pub const DT_DIR: u8 = 4;
pub const DT_BLK: u8 = 6;
pub const DT_REG: u8 = 8;
pub const DT_LNK: u8 = 10;
pub const DT_SOCK: u8 = 12;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Stat {
    pub st_dev: u64,
    pub st_ino: u64,
    pub st_nlink: u64,
    pub st_mode: u32,
    pub st_uid: u32,
    pub st_gid: u32,
    pub __pad0: u32,
    pub st_rdev: u64,
    pub st_size: i64,
    pub st_blksize: i64,
    pub st_blocks: i64,
    pub st_atime: i64,
    pub st_atime_nsec: i64,
    pub st_mtime: i64,
    pub st_mtime_nsec: i64,
    pub st_ctime: i64,
    pub st_ctime_nsec: i64,
    pub __unused: [i64; 3],
}

impl Stat {
    pub const fn zero() -> Stat {
        Stat {
            st_dev: 0,
            st_ino: 0,
            st_nlink: 0,
            st_mode: 0,
            st_uid: 0,
            st_gid: 0,
            __pad0: 0,
            st_rdev: 0,
            st_size: 0,
            st_blksize: 0,
            st_blocks: 0,
            st_atime: 0,
            st_atime_nsec: 0,
            st_mtime: 0,
            st_mtime_nsec: 0,
            st_ctime: 0,
            st_ctime_nsec: 0,
            __unused: [0; 3],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Timespec {
    pub tv_sec: i64,
    pub tv_nsec: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Timeval {
    pub tv_sec: i64,
    pub tv_usec: i64,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Dirent64 {
    pub d_ino: u64,
    pub d_off: i64,
    pub d_reclen: u16,
    pub d_type: u8,
    pub d_name: [u8; 256],
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct UtsName {
    pub sysname: [u8; 65],
    pub nodename: [u8; 65],
    pub release: [u8; 65],
    pub version: [u8; 65],
    pub machine: [u8; 65],
    pub domainname: [u8; 65],
}

impl UtsName {
    pub const fn zero() -> UtsName {
        UtsName {
            sysname: [0; 65],
            nodename: [0; 65],
            release: [0; 65],
            version: [0; 65],
            machine: [0; 65],
            domainname: [0; 65],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct KernelSigAction {
    pub handler: usize,
    pub flags: u64,
    pub restorer: usize,
    pub mask: u64,
}

pub const SYS_READ: usize = 0;
pub const SYS_WRITE: usize = 1;
pub const SYS_OPEN: usize = 2;
pub const SYS_CLOSE: usize = 3;
pub const SYS_STAT: usize = 4;
pub const SYS_FSTAT: usize = 5;
pub const SYS_LSTAT: usize = 6;
pub const SYS_POLL: usize = 7;
pub const SYS_LSEEK: usize = 8;
pub const SYS_MMAP: usize = 9;
pub const SYS_MPROTECT: usize = 10;
pub const SYS_MUNMAP: usize = 11;
pub const SYS_BRK: usize = 12;
pub const SYS_RT_SIGACTION: usize = 13;
pub const SYS_RT_SIGPROCMASK: usize = 14;
pub const SYS_RT_SIGRETURN: usize = 15;
pub const SYS_IOCTL: usize = 16;
pub const SYS_PIPE: usize = 22;
pub const SYS_SCHED_YIELD: usize = 24;
pub const SYS_DUP: usize = 32;
pub const SYS_DUP2: usize = 33;
pub const SYS_NANOSLEEP: usize = 35;
pub const SYS_GETPID: usize = 39;
pub const SYS_SOCKET: usize = 41;
pub const SYS_CONNECT: usize = 42;
pub const SYS_ACCEPT: usize = 43;
pub const SYS_SENDTO: usize = 44;
pub const SYS_RECVFROM: usize = 45;
pub const SYS_SENDMSG: usize = 46;
pub const SYS_RECVMSG: usize = 47;
pub const SYS_SHUTDOWN: usize = 48;
pub const SYS_BIND: usize = 49;
pub const SYS_LISTEN: usize = 50;
pub const SYS_GETSOCKNAME: usize = 51;
pub const SYS_SETSOCKOPT: usize = 54;
pub const SYS_GETSOCKOPT: usize = 55;
pub const SYS_CLONE: usize = 56;
pub const SYS_FORK: usize = 57;
pub const SYS_EXECVE: usize = 59;
pub const SYS_EXIT: usize = 60;
pub const SYS_WAIT4: usize = 61;
pub const SYS_KILL: usize = 62;
pub const SYS_UNAME: usize = 63;
pub const SYS_FCNTL: usize = 72;
pub const SYS_GETCWD: usize = 79;
pub const SYS_CHDIR: usize = 80;
pub const SYS_RENAME: usize = 82;
pub const SYS_MKDIR: usize = 83;
pub const SYS_RMDIR: usize = 84;
pub const SYS_CREAT: usize = 85;
pub const SYS_LINK: usize = 86;
pub const SYS_UNLINK: usize = 87;
pub const SYS_SYMLINK: usize = 88;
pub const SYS_READLINK: usize = 89;
pub const SYS_CHMOD: usize = 90;
pub const SYS_FCHMOD: usize = 91;
pub const SYS_CHOWN: usize = 92;
pub const SYS_FCHOWN: usize = 93;
pub const SYS_CHROOT: usize = 161;
pub const SYS_LCHOWN: usize = 94;
pub const SYS_GETTIMEOFDAY: usize = 96;
pub const SYS_GETRLIMIT: usize = 97;
pub const SYS_GETUID: usize = 102;
pub const SYS_GETGID: usize = 104;
pub const SYS_SETUID: usize = 105;
pub const SYS_SETGID: usize = 106;
pub const SYS_GETEUID: usize = 107;
pub const SYS_GETEGID: usize = 108;
pub const SYS_SETPGID: usize = 109;
pub const SYS_GETPPID: usize = 110;
pub const SYS_SETSID: usize = 112;
pub const SYS_GETGROUPS: usize = 115;
pub const SYS_SETGROUPS: usize = 116;
pub const SYS_SETRESUID: usize = 117;
pub const SYS_GETRESUID: usize = 118;
pub const SYS_SETRESGID: usize = 119;
pub const SYS_GETRESGID: usize = 120;
pub const SYS_GETPGID: usize = 121;
pub const SYS_SETHOSTNAME: usize = 170;
pub const SYS_GETTID: usize = 186;
pub const SYS_FUTEX: usize = 202;
pub const SYS_EXIT_GROUP: usize = 231;
pub const SYS_CLOCK_GETTIME: usize = 228;
pub const SYS_CLOCK_GETRES: usize = 229;
pub const SYS_EXIT_GROUP2: usize = 231;
pub const SYS_OPENAT: usize = 257;
pub const SYS_NEWFSTATAT: usize = 262;
pub const SYS_UNLINKAT: usize = 263;
pub const SYS_RENAMEAT: usize = 264;
pub const SYS_READLINKAT: usize = 267;
pub const SYS_FACCESSAT: usize = 269;
pub const SYS_GETRANDOM: usize = 318;
pub const SYS_MOUNT: usize = 165;
pub const SYS_UMOUNT2: usize = 166;
pub const SYS_REBOOT: usize = 169;
pub const SYS_ARCH_PRCTL: usize = 158;
pub const SYS_SET_TID_ADDRESS: usize = 218;
pub const SYS_GETDENTS64: usize = 217;
pub const SYS_PRLIMIT64: usize = 302;

#[inline(always)]
pub unsafe fn sc(nr: usize, a1: usize, a2: usize, a3: usize, a4: usize, a5: usize, a6: usize) -> isize {
    let ret: isize;
    asm!(
        "syscall",
        inlateout("rax") nr as isize => ret,
        in("rdi") a1,
        in("rsi") a2,
        in("rdx") a3,
        in("r10") a4,
        in("r8") a5,
        in("r9") a6,
        lateout("rcx") _,
        lateout("r11") _,
        options(nostack)
    );
    ret
}

#[inline(always)]
pub unsafe fn cvt(r: isize) -> isize {
    if r < 0 && r > -4096 {
        set_errno((-r) as i32);
        -1
    } else {
        r
    }
}

pub unsafe fn gettid_raw() -> isize {
    sc(SYS_GETTID, 0, 0, 0, 0, 0, 0)
}

// ---- files and descriptors -------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn read(fd: i32, buf: *mut u8, count: usize) -> isize {
    cvt(sc(SYS_READ, fd as usize, buf as usize, count, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn write(fd: i32, buf: *const u8, count: usize) -> isize {
    cvt(sc(SYS_WRITE, fd as usize, buf as usize, count, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn open(path: *const u8, flags: i32, mode: u32) -> i32 {
    cvt(sc(SYS_OPEN, path as usize, flags as usize, mode as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn openat(dirfd: i32, path: *const u8, flags: i32, mode: u32) -> i32 {
    cvt(sc(SYS_OPENAT, dirfd as usize, path as usize, flags as usize, mode as usize, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn close(fd: i32) -> i32 {
    cvt(sc(SYS_CLOSE, fd as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn lseek(fd: i32, off: i64, whence: i32) -> i64 {
    let r = sc(SYS_LSEEK, fd as usize, off as usize, whence as usize, 0, 0, 0);
    if r < 0 && r > -4096 {
        set_errno((-r) as i32);
        -1
    } else {
        r as i64
    }
}
#[no_mangle]
pub unsafe extern "C" fn stat(path: *const u8, st: *mut Stat) -> i32 {
    cvt(sc(SYS_NEWFSTATAT, AT_FDCWD as usize, path as usize, st as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn lstat(path: *const u8, st: *mut Stat) -> i32 {
    cvt(sc(SYS_NEWFSTATAT, AT_FDCWD as usize, path as usize, st as usize, 0x100, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fstat(fd: i32, st: *mut Stat) -> i32 {
    cvt(sc(SYS_FSTAT, fd as usize, st as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fstatat(dirfd: i32, path: *const u8, st: *mut Stat, flags: i32) -> i32 {
    cvt(sc(SYS_NEWFSTATAT, dirfd as usize, path as usize, st as usize, flags as usize, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn access(path: *const u8, mode: i32) -> i32 {
    cvt(sc(SYS_FACCESSAT, AT_FDCWD as usize, path as usize, mode as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn unlink(path: *const u8) -> i32 {
    cvt(sc(SYS_UNLINK, path as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn rmdir(path: *const u8) -> i32 {
    cvt(sc(SYS_RMDIR, path as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn mkdir(path: *const u8, mode: u32) -> i32 {
    cvt(sc(SYS_MKDIR, path as usize, mode as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn rename(old: *const u8, new: *const u8) -> i32 {
    cvt(sc(SYS_RENAME, old as usize, new as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn symlink(target: *const u8, link: *const u8) -> i32 {
    cvt(sc(SYS_SYMLINK, target as usize, link as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn readlink(path: *const u8, buf: *mut u8, size: usize) -> isize {
    cvt(sc(SYS_READLINK, path as usize, buf as usize, size, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn chdir(path: *const u8) -> i32 {
    cvt(sc(SYS_CHDIR, path as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn getcwd(buf: *mut u8, size: usize) -> *mut u8 {
    let r = sc(SYS_GETCWD, buf as usize, size, 0, 0, 0, 0);
    if r < 0 && r > -4096 {
        set_errno((-r) as i32);
        core::ptr::null_mut()
    } else {
        buf
    }
}
#[no_mangle]
pub unsafe extern "C" fn chmod(path: *const u8, mode: u32) -> i32 {
    cvt(sc(SYS_CHMOD, path as usize, mode as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fchmod(fd: i32, mode: u32) -> i32 {
    cvt(sc(SYS_FCHMOD, fd as usize, mode as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn chown(path: *const u8, uid: u32, gid: u32) -> i32 {
    cvt(sc(SYS_CHOWN, path as usize, uid as usize, gid as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn lchown(path: *const u8, uid: u32, gid: u32) -> i32 {
    cvt(sc(SYS_LCHOWN, path as usize, uid as usize, gid as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fchown(fd: i32, uid: u32, gid: u32) -> i32 {
    cvt(sc(SYS_FCHOWN, fd as usize, uid as usize, gid as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn dup(fd: i32) -> i32 {
    cvt(sc(SYS_DUP, fd as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn dup2(old: i32, new: i32) -> i32 {
    if old == new {
        if fcntl(old, 1, 0) < 0 {
            return -1;
        }
        return new;
    }
    cvt(sc(SYS_DUP2, old as usize, new as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn pipe(fds: *mut i32) -> i32 {
    cvt(sc(SYS_PIPE, fds as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn ioctl(fd: i32, req: u64, arg: usize) -> i32 {
    cvt(sc(SYS_IOCTL, fd as usize, req as usize, arg, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fcntl(fd: i32, cmd: i32, arg: usize) -> i32 {
    cvt(sc(SYS_FCNTL, fd as usize, cmd as usize, arg, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn isatty(fd: i32) -> i32 {
    let mut t: [u8; 40] = [0; 40];
    // TCGETS
    if ioctl(fd, 0x5401, t.as_mut_ptr() as usize) == 0 {
        1
    } else {
        set_errno(ENOTTY);
        0
    }
}
#[no_mangle]
pub unsafe extern "C" fn getdents64(fd: i32, buf: *mut u8, count: usize) -> isize {
    cvt(sc(SYS_GETDENTS64, fd as usize, buf as usize, count, 0, 0, 0))
}

// ---- memory ----------------------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn mmap(
    addr: *mut u8,
    len: usize,
    prot: i32,
    flags: i32,
    fd: i32,
    off: i64,
) -> *mut u8 {
    let r = sc(
        SYS_MMAP,
        addr as usize,
        len,
        prot as usize,
        flags as usize,
        fd as usize,
        off as usize,
    );
    if r < 0 && r > -4096 {
        set_errno((-r) as i32);
        MAP_FAILED
    } else {
        r as *mut u8
    }
}
#[no_mangle]
pub unsafe extern "C" fn munmap(addr: *mut u8, len: usize) -> i32 {
    cvt(sc(SYS_MUNMAP, addr as usize, len, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn mprotect(addr: *mut u8, len: usize, prot: i32) -> i32 {
    cvt(sc(SYS_MPROTECT, addr as usize, len, prot as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn brk(addr: *mut u8) -> *mut u8 {
    sc(SYS_BRK, addr as usize, 0, 0, 0, 0, 0) as *mut u8
}
#[no_mangle]
pub unsafe extern "C" fn sbrk(increment: isize) -> *mut u8 {
    let cur = brk(core::ptr::null_mut());
    if increment == 0 {
        return cur;
    }
    let want = cur.offset(increment);
    let got = brk(want);
    if got == want {
        cur
    } else {
        set_errno(ENOMEM);
        usize::MAX as *mut u8
    }
}

// ---- process and signals ---------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn exit_group(code: i32) -> ! {
    sc(SYS_EXIT_GROUP, code as usize, 0, 0, 0, 0, 0);
    loop {
        core::hint::spin_loop();
    }
}
#[no_mangle]
pub unsafe extern "C" fn _exit(code: i32) -> ! {
    sc(SYS_EXIT, code as usize, 0, 0, 0, 0, 0);
    loop {
        core::hint::spin_loop();
    }
}
#[no_mangle]
pub unsafe extern "C" fn _Exit(code: i32) -> ! {
    exit_group(code)
}
#[no_mangle]
pub unsafe extern "C" fn getpid() -> i32 {
    sc(SYS_GETPID, 0, 0, 0, 0, 0, 0) as i32
}
#[no_mangle]
pub unsafe extern "C" fn getppid() -> i32 {
    sc(SYS_GETPPID, 0, 0, 0, 0, 0, 0) as i32
}
#[no_mangle]
pub unsafe extern "C" fn gettid() -> i32 {
    sc(SYS_GETTID, 0, 0, 0, 0, 0, 0) as i32
}
#[no_mangle]
pub unsafe extern "C" fn getuid() -> u32 {
    sc(SYS_GETUID, 0, 0, 0, 0, 0, 0) as u32
}
#[no_mangle]
pub unsafe extern "C" fn geteuid() -> u32 {
    sc(SYS_GETEUID, 0, 0, 0, 0, 0, 0) as u32
}
#[no_mangle]
pub unsafe extern "C" fn getgid() -> u32 {
    sc(SYS_GETGID, 0, 0, 0, 0, 0, 0) as u32
}
#[no_mangle]
pub unsafe extern "C" fn getegid() -> u32 {
    sc(SYS_GETEGID, 0, 0, 0, 0, 0, 0) as u32
}
#[no_mangle]
pub unsafe extern "C" fn setuid(uid: u32) -> i32 {
    cvt(sc(SYS_SETUID, uid as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn setgid(gid: u32) -> i32 {
    cvt(sc(SYS_SETGID, gid as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn seteuid(uid: u32) -> i32 {
    cvt(sc(SYS_SETRESUID, u32::MAX as usize, uid as usize, u32::MAX as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn setegid(gid: u32) -> i32 {
    cvt(sc(SYS_SETRESGID, u32::MAX as usize, gid as usize, u32::MAX as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn fork() -> i32 {
    cvt(sc(SYS_FORK, 0, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn execve(path: *const u8, argv: *const *const u8, envp: *const *const u8) -> i32 {
    cvt(sc(SYS_EXECVE, path as usize, argv as usize, envp as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn execv(path: *const u8, argv: *const *const u8) -> i32 {
    execve(path, argv, crate::start::environ as *const *const u8)
}
#[no_mangle]
pub unsafe extern "C" fn execvp(file: *const u8, argv: *const *const u8) -> i32 {
    if core::ptr::read(file) == b'/' {
        return execv(file, argv);
    }
    let paths = getenv(b"PATH\0".as_ptr());
    let mut list = [0u8; 4096];
    let mut n = 0usize;
    if !paths.is_null() {
        let mut i = 0usize;
        while *paths.add(i) != 0 && n + 1 < list.len() {
            list[n] = *paths.add(i);
            n += 1;
            i += 1;
        }
    } else {
        let def = b"/usr/local/bin:/usr/bin:/bin\0";
        list[..def.len()].copy_from_slice(def);
        n = def.len() - 1;
    }
    let mut start = 0usize;
    let mut i = 0usize;
    let mut buf = [0u8; 1024];
    loop {
        let end = i == n || list[i] == b':';
        if end {
            let mut k = 0usize;
            let mut fi = start;
            while fi < i && k + 1 < buf.len() {
                buf[k] = list[fi];
                k += 1;
                fi += 1;
            }
            buf[k] = b'/';
            k += 1;
            let mut c = 0usize;
            while *file.add(c) != 0 && k + 1 < buf.len() {
                buf[k] = *file.add(c);
                k += 1;
                c += 1;
            }
            buf[k] = 0;
            execv(buf.as_ptr(), argv);
            if i == n {
                break;
            }
            start = i + 1;
        }
        if i == n {
            break;
        }
        i += 1;
    }
    set_errno(ENOENT);
    -1
}
#[no_mangle]
pub unsafe extern "C" fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32 {
    cvt(sc(SYS_WAIT4, pid as usize, status as usize, options as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn wait(status: *mut i32) -> i32 {
    waitpid(-1, status, 0)
}
#[no_mangle]
pub unsafe extern "C" fn wait4(pid: i32, status: *mut i32, options: i32, ru: *mut u8) -> i32 {
    cvt(sc(SYS_WAIT4, pid as usize, status as usize, options as usize, ru as usize, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn kill(pid: i32, sig: i32) -> i32 {
    cvt(sc(SYS_KILL, pid as usize, sig as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn raise(sig: i32) -> i32 {
    kill(getpid(), sig)
}
#[no_mangle]
pub unsafe extern "C" fn setsid() -> i32 {
    cvt(sc(SYS_SETSID, 0, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn setpgid(pid: i32, pgid: i32) -> i32 {
    cvt(sc(SYS_SETPGID, pid as usize, pgid as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn getpgid(pid: i32) -> i32 {
    cvt(sc(SYS_GETPGID, pid as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn signal(sig: i32, handler: usize) -> usize {
    let mut old = KernelSigAction {
        handler: 0,
        flags: 0,
        restorer: 0,
        mask: 0,
    };
    let act = KernelSigAction {
        handler,
        flags: 0x04000000, // SA_RESTORER
        restorer: __air_rt_sigreturn as usize,
        mask: 0,
    };
    if sc(SYS_RT_SIGACTION, sig as usize, &act as *const _ as usize, &mut old as *mut _ as usize, 8, 0, 0) < 0 {
        set_errno(EINVAL);
        return usize::MAX;
    }
    old.handler
}
extern "C" {
    fn __air_rt_sigreturn();
}
core::arch::global_asm!(
    r#"
    .globl __air_rt_sigreturn
    .type __air_rt_sigreturn, @function
__air_rt_sigreturn:
    mov rax, 15
    syscall
    .size __air_rt_sigreturn, .-__air_rt_sigreturn
"#
);
#[no_mangle]
pub unsafe extern "C" fn sigaction(sig: i32, act: *const KernelSigAction, old: *mut KernelSigAction) -> i32 {
    cvt(sc(SYS_RT_SIGACTION, sig as usize, act as usize, old as usize, 8, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sigprocmask(how: i32, set: *const u64, old: *mut u64) -> i32 {
    cvt(sc(SYS_RT_SIGPROCMASK, how as usize, set as usize, old as usize, 8, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sigemptyset(set: *mut u64) -> i32 {
    if !set.is_null() {
        *set = 0;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn sigfillset(set: *mut u64) -> i32 {
    if !set.is_null() {
        *set = u64::MAX;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn sigaddset(set: *mut u64, sig: i32) -> i32 {
    if !set.is_null() && sig > 0 && sig <= 64 {
        *set |= 1u64 << ((sig - 1) as u32);
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn sigdelset(set: *mut u64, sig: i32) -> i32 {
    if !set.is_null() && sig > 0 && sig <= 64 {
        *set &= !(1u64 << ((sig - 1) as u32));
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn sigismember(set: *const u64, sig: i32) -> i32 {
    if set.is_null() || sig <= 0 || sig > 64 {
        return -1;
    }
    ((*set >> ((sig - 1) as u32)) & 1) as i32
}
#[no_mangle]
pub unsafe extern "C" fn uname(buf: *mut UtsName) -> i32 {
    cvt(sc(SYS_UNAME, buf as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn gethostname(buf: *mut u8, len: usize) -> i32 {
    let mut u = UtsName::zero();
    if uname(&mut u) < 0 {
        return -1;
    }
    let mut i = 0usize;
    while i + 1 < len && u.nodename[i] != 0 {
        *buf.add(i) = u.nodename[i];
        i += 1;
    }
    if len > 0 {
        *buf.add(i) = 0;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn sethostname(name: *const u8, len: usize) -> i32 {
    cvt(sc(SYS_SETHOSTNAME, name as usize, len, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn mount(
    src: *const u8,
    target: *const u8,
    fstype: *const u8,
    flags: u64,
    data: *const u8,
) -> i32 {
    cvt(sc(SYS_MOUNT, src as usize, target as usize, fstype as usize, flags as usize, data as usize, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn umount2(target: *const u8, flags: i32) -> i32 {
    cvt(sc(SYS_UMOUNT2, target as usize, flags as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn umount(target: *const u8) -> i32 {
    umount2(target, 0)
}
#[no_mangle]
pub unsafe extern "C" fn reboot(cmd: i32) -> i32 {
    cvt(sc(SYS_REBOOT, 0xfee1dead, 0x28121969, cmd as usize, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn chroot(path: *const u8) -> i32 {
    cvt(sc(SYS_CHROOT, path as usize, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn getrandom(buf: *mut u8, len: usize, flags: u32) -> isize {
    cvt(sc(SYS_GETRANDOM, buf as usize, len, flags as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn prctl(op: i32, a2: usize, a3: usize, a4: usize, a5: usize) -> i32 {
    cvt(sc(157, op as usize, a2, a3, a4, a5, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn nanosleep(req: *const Timespec, rem: *mut Timespec) -> i32 {
    cvt(sc(SYS_NANOSLEEP, req as usize, rem as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn clock_gettime(clk: i32, ts: *mut Timespec) -> i32 {
    cvt(sc(SYS_CLOCK_GETTIME, clk as usize, ts as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn clock_getres(clk: i32, ts: *mut Timespec) -> i32 {
    cvt(sc(SYS_CLOCK_GETRES, clk as usize, ts as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn gettimeofday(tv: *mut Timeval, tz: *mut u8) -> i32 {
    cvt(sc(SYS_GETTIMEOFDAY, tv as usize, tz as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sched_yield() -> i32 {
    cvt(sc(SYS_SCHED_YIELD, 0, 0, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn sysconf(name: i32) -> i64 {
    match name {
        30 => 4096,          // _SC_PAGESIZE
        39 => 100,           // _SC_NPROCESSORS_ONLN
        6 => 4096,           // _SC_CLK_TCK? keep plausible
        4 => 256,            // _SC_OPEN_MAX
        _ => 4096,
    }
}
#[no_mangle]
pub unsafe extern "C" fn getpagesize() -> i32 {
    4096
}

extern "C" {
    pub fn getenv(name: *const u8) -> *mut u8;
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct RLimit {
    pub rlim_cur: u64,
    pub rlim_max: u64,
}
#[no_mangle]
pub unsafe extern "C" fn getrlimit(res: i32, rlim: *mut RLimit) -> i32 {
    cvt(sc(SYS_GETRLIMIT, res as usize, rlim as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn setrlimit(res: i32, rlim: *const RLimit) -> i32 {
    cvt(sc(160, res as usize, rlim as usize, 0, 0, 0, 0)) as i32
}
#[no_mangle]
pub unsafe extern "C" fn __stack_chk_fail() -> ! {
    write(2, b"stack smashing detected\n".as_ptr(), 23);
    abort()
}
#[no_mangle]
pub static __stack_chk_guard: usize = 0x5a5a5a5a5a5a5a5a;
extern "C" {
    pub fn abort() -> !;
}
