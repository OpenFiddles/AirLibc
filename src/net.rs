//! Sockets, address conversion, /etc/hosts and a DNS client (getaddrinfo,
//! gethostbyname).

use crate::errno::*;
use crate::malloc::{calloc, free, malloc};
use crate::string::{memcpy, memset, strcmp, strlen};
use crate::sys;
use crate::sys::sc;

pub const AF_UNSPEC: i32 = 0;
pub const AF_UNIX: i32 = 1;
pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const SOCK_STREAM: i32 = 1;
pub const SOCK_DGRAM: i32 = 2;
pub const SOCK_RAW: i32 = 3;
pub const SOCK_SEQPACKET: i32 = 5;
pub const SOL_SOCKET: i32 = 1;
pub const SO_REUSEADDR: i32 = 2;
pub const SO_ERROR: i32 = 4;
pub const SO_RCVTIMEO: i32 = 20;
pub const SO_SNDTIMEO: i32 = 21;
pub const SO_KEEPALIVE: i32 = 9;
pub const SO_BROADCAST: i32 = 6;
pub const SO_RCVBUF: i32 = 8;
pub const SO_SNDBUF: i32 = 7;
pub const IPPROTO_TCP: i32 = 6;
pub const IPPROTO_UDP: i32 = 17;
pub const IPPROTO_IP: i32 = 0;
pub const IP_TTL: i32 = 2;
pub const TCP_NODELAY: i32 = 1;
pub const SHUT_RD: i32 = 0;
pub const SHUT_WR: i32 = 1;
pub const SHUT_RDWR: i32 = 2;
pub const MSG_DONTWAIT: i32 = 0x40;
pub const MSG_NOSIGNAL: i32 = 0x4000;
pub const MSG_PEEK: i32 = 0x2;
pub const MSG_WAITALL: i32 = 0x100;

pub const SYS_SOCKETPAIR: usize = 53;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddr {
    pub sa_family: u16,
    pub sa_data: [u8; 14],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddrIn {
    pub sin_family: u16,
    pub sin_port: u16,
    pub sin_addr: u32,
    pub sin_zero: [u8; 8],
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct InAddr {
    pub s_addr: u32,
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SockAddrIn6 {
    pub sin6_family: u16,
    pub sin6_port: u16,
    pub sin6_flowinfo: u32,
    pub sin6_addr: [u8; 16],
    pub sin6_scope_id: u32,
}
#[repr(C)]
pub struct Timeval64 {
    pub tv_sec: i64,
    pub tv_usec: i64,
}
#[repr(C)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

#[no_mangle]
pub extern "C" fn htons(v: u16) -> u16 {
    v.to_be()
}
#[no_mangle]
pub extern "C" fn ntohs(v: u16) -> u16 {
    u16::from_be(v)
}
#[no_mangle]
pub extern "C" fn htonl(v: u32) -> u32 {
    v.to_be()
}
#[no_mangle]
pub extern "C" fn ntohl(v: u32) -> u32 {
    u32::from_be(v)
}

#[no_mangle]
pub unsafe extern "C" fn socket(domain: i32, ty: i32, proto: i32) -> i32 {
    cvt_int(sc(sys::SYS_SOCKET, domain as usize, ty as usize, proto as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn socketpair(domain: i32, ty: i32, proto: i32, sv: *mut i32) -> i32 {
    cvt_int(sc(SYS_SOCKETPAIR, domain as usize, ty as usize, proto as usize, sv as usize, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn bind(fd: i32, addr: *const u8, len: u32) -> i32 {
    cvt_int(sc(sys::SYS_BIND, fd as usize, addr as usize, len as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn listen(fd: i32, backlog: i32) -> i32 {
    cvt_int(sc(sys::SYS_LISTEN, fd as usize, backlog as usize, 0, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn accept(fd: i32, addr: *mut u8, len: *mut u32) -> i32 {
    cvt_int(sc(sys::SYS_ACCEPT, fd as usize, addr as usize, len as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn accept4(fd: i32, addr: *mut u8, len: *mut u32, flags: i32) -> i32 {
    cvt_int(sc(288, fd as usize, addr as usize, len as usize, flags as usize, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn connect(fd: i32, addr: *const u8, len: u32) -> i32 {
    cvt_int(sc(sys::SYS_CONNECT, fd as usize, addr as usize, len as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn send(fd: i32, buf: *const u8, len: usize, flags: i32) -> isize {
    sys::cvt(sc(sys::SYS_SENDTO, fd as usize, buf as usize, len, flags as usize, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn sendto(
    fd: i32,
    buf: *const u8,
    len: usize,
    flags: i32,
    addr: *const u8,
    alen: u32,
) -> isize {
    sys::cvt(sc(sys::SYS_SENDTO, fd as usize, buf as usize, len, flags as usize, addr as usize, alen as usize))
}
#[no_mangle]
pub unsafe extern "C" fn recv(fd: i32, buf: *mut u8, len: usize, flags: i32) -> isize {
    sys::cvt(sc(sys::SYS_RECVFROM, fd as usize, buf as usize, len, flags as usize, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn recvfrom(
    fd: i32,
    buf: *mut u8,
    len: usize,
    flags: i32,
    addr: *mut u8,
    alen: *mut u32,
) -> isize {
    sys::cvt(sc(sys::SYS_RECVFROM, fd as usize, buf as usize, len, flags as usize, addr as usize, alen as usize))
}
#[no_mangle]
pub unsafe extern "C" fn shutdown(fd: i32, how: i32) -> i32 {
    cvt_int(sc(sys::SYS_SHUTDOWN, fd as usize, how as usize, 0, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn setsockopt(fd: i32, level: i32, opt: i32, val: *const u8, len: u32) -> i32 {
    cvt_int(sc(sys::SYS_SETSOCKOPT, fd as usize, level as usize, opt as usize, val as usize, len as usize, 0))
}
#[no_mangle]
pub unsafe extern "C" fn getsockopt(fd: i32, level: i32, opt: i32, val: *mut u8, len: *mut u32) -> i32 {
    cvt_int(sc(sys::SYS_GETSOCKOPT, fd as usize, level as usize, opt as usize, val as usize, len as usize, 0))
}
#[no_mangle]
pub unsafe extern "C" fn getsockname(fd: i32, addr: *mut u8, len: *mut u32) -> i32 {
    cvt_int(sc(sys::SYS_GETSOCKNAME, fd as usize, addr as usize, len as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn getpeername(fd: i32, addr: *mut u8, len: *mut u32) -> i32 {
    cvt_int(sc(52, fd as usize, addr as usize, len as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn poll(fds: *mut PollFd, nfds: u64, timeout: i32) -> i32 {
    cvt_int(sc(sys::SYS_POLL, fds as usize, nfds as usize, timeout as usize, 0, 0, 0))
}
#[no_mangle]
pub unsafe extern "C" fn select(
    nfds: i32,
    rfds: *mut u8,
    wfds: *mut u8,
    efds: *mut u8,
    tv: *mut Timeval64,
) -> i32 {
    cvt_int(sc(23, nfds as usize, rfds as usize, wfds as usize, efds as usize, tv as usize, 0))
}

fn cvt_int(r: isize) -> i32 {
    if r < 0 && r > -4096 {
        unsafe { set_errno((-r) as i32) };
        -1
    } else {
        r as i32
    }
}

// ---- address conversion ----------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn inet_pton(af: i32, src: *const u8, dst: *mut u8) -> i32 {
    if af == AF_INET {
        let mut parts = [0u32; 4];
        let mut p = src;
        for k in 0..4 {
            if *p < b'0' || *p > b'9' {
                return 0;
            }
            let mut v = 0u32;
            let mut digits = 0;
            while *p >= b'0' && *p <= b'9' {
                v = v * 10 + (*p - b'0') as u32;
                if v > 255 {
                    return 0;
                }
                p = p.add(1);
                digits += 1;
            }
            if digits == 0 {
                return 0;
            }
            if k < 3 {
                if *p != b'.' {
                    return 0;
                }
                p = p.add(1);
            }
            parts[k] = v;
        }
        if *p != 0 {
            return 0;
        }
        let v = (parts[0] << 24) | (parts[1] << 16) | (parts[2] << 8) | parts[3];
        core::ptr::copy_nonoverlapping(v.to_be_bytes().as_ptr(), dst, 4);
        1
    } else if af == AF_INET6 {
        // basic IPv6 text parser: groups separated by ':', "::" expansion
        let mut groups = [0u16; 8];
        let mut count = 0usize;
        let mut p = src;
        let mut seen_double = false;
        let mut dbl_at = 8usize;
        if *p == b':' {
            if *p.add(1) == b':' {
                p = p.add(2);
                seen_double = true;
                dbl_at = 0;
            } else {
                return 0;
            }
        }
        if *p == 0 {
            return 0;
        }
        loop {
            if *p == 0 {
                break;
            }
            if count >= 8 {
                return 0;
            }
            let mut v = 0u32;
            let mut digits = 0;
            while *p != 0 && *p != b':' {
                let c = *p;
                let d = if c >= b'0' && c <= b'9' {
                    (c - b'0') as u32
                } else if c >= b'a' && c <= b'f' {
                    (c - b'a' + 10) as u32
                } else if c >= b'A' && c <= b'F' {
                    (c - b'A' + 10) as u32
                } else {
                    return 0;
                };
                v = v * 16 + d;
                if v > 0xffff {
                    return 0;
                }
                digits += 1;
                p = p.add(1);
            }
            if digits == 0 {
                // "::" encountered after a group
                if *p == b':' && *p.add(1) == b':' {
                    seen_double = true;
                    dbl_at = count;
                    p = p.add(2);
                    if *p == 0 {
                        break;
                    }
                    continue;
                }
                return 0;
            }
            groups[count] = v as u16;
            count += 1;
            if *p == b':' {
                p = p.add(1);
                if *p == b':' {
                    // second part of "::"
                    if seen_double {
                        return 0;
                    }
                    seen_double = true;
                    dbl_at = count;
                    p = p.add(1);
                    if *p == 0 {
                        break;
                    }
                }
            }
        }
        if seen_double {
            if count == 8 {
                return 0;
            }
            let tail = count - dbl_at;
            let mut j = 0usize;
            while j < tail {
                groups[8 - 1 - j] = groups[count - 1 - j];
                j += 1;
            }
            for j in dbl_at..8 - tail {
                groups[j] = 0;
            }
            count = 8;
        } else if count != 8 {
            return 0;
        }
        let mut o = 0usize;
        for g in groups {
            let b = g.to_be_bytes();
            *dst.add(o) = b[0];
            *dst.add(o + 1) = b[1];
            o += 2;
        }
        1
    } else {
        set_errno(EAFNOSUPPORT);
        -1
    }
}

#[no_mangle]
pub unsafe extern "C" fn inet_ntop(af: i32, src: *const u8, dst: *mut u8, size: u32) -> *const u8 {
    let mut out = [0u8; 64];
    let mut n = 0usize;
    if af == AF_INET {
        let mut v = [0u8; 4];
        if !src.is_null() {
            core::ptr::copy_nonoverlapping(src, v.as_mut_ptr(), 4);
        } else {
            return core::ptr::null();
        }
        for k in 0..4 {
            let part = v[k];
            let mut num = [0u8; 3];
            let mut l = 0;
            if part == 0 {
                num[0] = b'0';
                l = 1;
            } else {
                let mut x = part;
                while x > 0 {
                    num[l] = b'0' + x % 10;
                    x /= 10;
                    l += 1;
                }
                num[..l].reverse();
            }
            for j in 0..l {
                out[n] = num[j];
                n += 1;
            }
            if k < 3 {
                out[n] = b'.';
                n += 1;
            }
        }
    } else if af == AF_INET6 {
        let s: &[u8] = b"::";
        let _ = s;
        let mut groups = [0u16; 8];
        for k in 0..8 {
            groups[k] = ((*src.add(k * 2) as u16) << 8) | *src.add(k * 2 + 1) as u16;
        }
        // find longest run of zeros (length >= 2) for "::" compression
        let mut best_start = 8usize;
        let mut best_len = 0usize;
        let mut i = 0usize;
        while i < 8 {
            if groups[i] == 0 {
                let mut j = i;
                while j < 8 && groups[j] == 0 {
                    j += 1;
                }
                if j - i > best_len && j - i >= 2 {
                    best_start = i;
                    best_len = j - i;
                }
                i = j;
            } else {
                i += 1;
            }
        }
        let mut first = true;
        let mut after_compress = false;
        let mut k = 0usize;
        while k < 8 {
            if k == best_start {
                if first {
                    out[n] = b':';
                    n += 1;
                    out[n] = b':';
                    n += 1;
                } else {
                    out[n] = b':';
                    n += 1;
                    out[n] = b':';
                    n += 1;
                }
                first = false;
                after_compress = true;
                k += best_len;
                continue;
            }
            if !first && !after_compress {
                out[n] = b':';
                n += 1;
            }
            after_compress = false;
            first = false;
            let mut x = groups[k] as u32;
            let mut tmp = [0u8; 4];
            let mut l = 0;
            if x == 0 {
                tmp[0] = b'0';
                l = 1;
            } else {
                while x > 0 {
                    tmp[l] = b"0123456789abcdef"[(x & 0xf) as usize];
                    x >>= 4;
                    l += 1;
                }
                tmp[..l].reverse();
            }
            for j in 0..l {
                out[n] = tmp[j];
                n += 1;
            }
            k += 1;
        }
    } else {
        set_errno(EAFNOSUPPORT);
        return core::ptr::null();
    }
    if n + 1 > size as usize {
        set_errno(ENOSPC);
        return core::ptr::null();
    }
    memcpy(dst, out.as_ptr(), n);
    *dst.add(n) = 0;
    dst
}

#[no_mangle]
pub unsafe extern "C" fn inet_aton(s: *const u8, addr: *mut InAddr) -> i32 {
    let mut buf = [0u8; 4];
    if inet_pton(AF_INET, s, buf.as_mut_ptr()) == 1 {
        (*addr).s_addr = u32::from_ne_bytes(buf);
        1
    } else {
        0
    }
}
#[no_mangle]
pub unsafe extern "C" fn inet_addr(s: *const u8) -> u32 {
    let mut a = InAddr { s_addr: 0 };
    if inet_aton(s, &mut a) == 0 {
        u32::MAX
    } else {
        a.s_addr
    }
}
#[no_mangle]
pub unsafe extern "C" fn inet_ntoa(a: InAddr) -> *const u8 {
    static mut BUF: [u8; 16] = [0; 16];
    let b = a.s_addr.to_ne_bytes();
    inet_ntop(AF_INET, b.as_ptr(), (&raw mut BUF) as *mut u8, 16)
}

// ---- addrinfo / hostent ----------------------------------------------------

#[repr(C)]
pub struct AddrInfo {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addrlen: u32,
    pub ai_addr: *mut u8,
    pub ai_canonname: *mut u8,
    pub ai_next: *mut AddrInfo,
}

pub const AI_PASSIVE: i32 = 0x1;
pub const AI_CANONNAME: i32 = 0x2;
pub const AI_NUMERICHOST: i32 = 0x4;
pub const AI_NUMERICSERV: i32 = 0x400;
pub const AI_ADDRCONFIG: i32 = 0x20;

pub const EAI_NONAME: i32 = -2;
pub const EAI_AGAIN: i32 = -3;
pub const EAI_FAIL: i32 = -4;
pub const EAI_FAMILY: i32 = -6;
pub const EAI_SOCKTYPE: i32 = -7;
pub const EAI_SERVICE: i32 = -8;
pub const EAI_MEMORY: i32 = -10;
pub const EAI_SYSTEM: i32 = -11;

unsafe fn parse_uint(s: *const u8) -> Option<u32> {
    if s.is_null() || *s == 0 {
        return None;
    }
    let mut v: u32 = 0;
    let mut p = s;
    while *p != 0 {
        if *p < b'0' || *p > b'9' {
            return None;
        }
        v = v * 10 + (*p - b'0') as u32;
        p = p.add(1);
    }
    Some(v)
}

unsafe fn service_port(name: *const u8, socktype: i32) -> Option<u16> {
    if let Some(p) = parse_uint(name) {
        return Some(p as u16);
    }
    let services: [(&[u8], u16, i32); 8] = [
        (b"http\0", 80, SOCK_STREAM),
        (b"https\0", 443, SOCK_STREAM),
        (b"domain\0", 53, SOCK_DGRAM),
        (b"dns\0", 53, SOCK_DGRAM),
        (b"ssh\0", 22, SOCK_STREAM),
        (b"smtp\0", 25, SOCK_STREAM),
        (b"ntp\0", 123, SOCK_DGRAM),
        (b"ftp\0", 21, SOCK_STREAM),
    ];
    for (n, port, ty) in services {
        if strcmp(name, n.as_ptr()) == 0 && (socktype == 0 || socktype == ty) {
            return Some(port);
        }
    }
    None
}

// /etc/hosts lookup (name -> list of IPv4 in host byte order network bytes)
unsafe fn hosts_lookup(name: *const u8, out: &mut [[u8; 4]; 8]) -> usize {
    let mut path = b"/etc/hosts\0".as_ptr();
    let envp = crate::stdlib::getenv(b"AIRLIBC_HOSTS\0".as_ptr());
    if !envp.is_null() {
        path = envp;
    }
    let fd = sys::open(path, sys::O_RDONLY, 0);
    if fd < 0 {
        return 0;
    }
    let mut buf = [0u8; 4096];
    let n = sys::read(fd, buf.as_mut_ptr(), buf.len());
    sys::close(fd);
    if n <= 0 {
        return 0;
    }
    let mut count = 0usize;
    let mut i = 0usize;
    let text = &buf[..n as usize];
    while i < text.len() && count < 8 {
        // skip whitespace / comments
        while i < text.len() && (text[i] == b' ' || text[i] == b'\t' || text[i] == b'\r') {
            i += 1;
        }
        if i >= text.len() || text[i] == b'#' || text[i] == b'\n' {
            while i < text.len() && text[i] != b'\n' {
                i += 1;
            }
            i += 1;
            continue;
        }
        let ip_start = i;
        while i < text.len() && text[i] != b' ' && text[i] != b'\t' && text[i] != b'\n' && text[i] != b'\r' {
            i += 1;
        }
        let mut ipbuf = [0u8; 32];
        let iplen = i - ip_start;
        if iplen == 0 || iplen >= ipbuf.len() {
            while i < text.len() && text[i] != b'\n' {
                i += 1;
            }
            i += 1;
            continue;
        }
        memcpy(ipbuf.as_mut_ptr(), text.as_ptr().add(ip_start), iplen);
        ipbuf[iplen] = 0;
        let mut ip4 = [0u8; 4];
        let is_v4 = inet_pton(AF_INET, ipbuf.as_ptr(), ip4.as_mut_ptr()) == 1;
        let mut match_here = false;
        loop {
            while i < text.len() && (text[i] == b' ' || text[i] == b'\t') {
                i += 1;
            }
            if i >= text.len() || text[i] == b'\n' || text[i] == b'#' || text[i] == b'\r' {
                break;
            }
            let name_start = i;
            while i < text.len() && text[i] != b' ' && text[i] != b'\t' && text[i] != b'\n' && text[i] != b'#' && text[i] != b'\r' {
                i += 1;
            }
            let nlen = i - name_start;
            let want = strlen(name);
            if nlen == want && crate::string::strncmp(text.as_ptr().add(name_start), name, want) == 0 {
                match_here = true;
            }
        }
        if match_here && is_v4 && count < 8 {
            out[count] = ip4;
            count += 1;
        }
        while i < text.len() && text[i] != b'\n' {
            i += 1;
        }
        i += 1;
    }
    count
}

unsafe fn resolv_nameservers(out: &mut [[u8; 4]; 4], custom: *const u8) -> usize {
    if !custom.is_null() {
        let mut ip = [0u8; 4];
        if inet_pton(AF_INET, custom, ip.as_mut_ptr()) == 1 {
            out[0] = ip;
            return 1;
        }
    }
    let mut path = b"/etc/resolv.conf\0".as_ptr();
    let envp = crate::stdlib::getenv(b"AIRLIBC_RESOLV_CONF\0".as_ptr());
    if !envp.is_null() {
        path = envp;
    }
    let fd = sys::open(path, sys::O_RDONLY, 0);
    if fd >= 0 {
        let mut buf = [0u8; 2048];
        let n = sys::read(fd, buf.as_mut_ptr(), buf.len());
        sys::close(fd);
        if n > 0 {
            let text = &buf[..n as usize];
            let mut i = 0usize;
            let mut count = 0usize;
            while i < text.len() && count < 4 {
                while i < text.len() && (text[i] == b' ' || text[i] == b'\t') {
                    i += 1;
                }
                if text.len() - i >= 10 && &text[i..i + 10] == b"nameserver" {
                    i += 10;
                    while i < text.len() && (text[i] == b' ' || text[i] == b'\t') {
                        i += 1;
                    }
                    let start = i;
                    while i < text.len() && text[i] != b'\n' && text[i] != b' ' && text[i] != b'\r' && text[i] != b'#' {
                        i += 1;
                    }
                    let mut ipbuf = [0u8; 64];
                    let l = i - start;
                    if l > 0 && l < ipbuf.len() {
                        memcpy(ipbuf.as_mut_ptr(), text.as_ptr().add(start), l);
                        ipbuf[l] = 0;
                        let mut ip = [0u8; 4];
                        if inet_pton(AF_INET, ipbuf.as_ptr(), ip.as_mut_ptr()) == 1 {
                            out[count] = ip;
                            count += 1;
                        }
                    }
                }
                while i < text.len() && text[i] != b'\n' {
                    i += 1;
                }
                i += 1;
            }
            if count > 0 {
                return count;
            }
        }
    }
    if !custom.is_null() {
        let mut ip = [0u8; 4];
        if inet_pton(AF_INET, custom, ip.as_mut_ptr()) == 1 {
            out[0] = ip;
            return 1;
        }
    }
    out[0] = [8, 8, 8, 8];
    out[1] = [1, 1, 1, 1];
    2
}

static DNS_ID: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0x1234);

unsafe fn dns_query(name: *const u8, qtype: u16, out: &mut [[u8; 4]; 8]) -> usize {
    let mut ns = [[0u8; 4]; 4];
    let custom = crate::stdlib::getenv(b"AIRLIBC_DNS_SERVER\0".as_ptr());
    let nservers = resolv_nameservers(&mut ns, custom);
    if nservers == 0 {
        return 0;
    }
    // Build query packet
    let mut pkt = [0u8; 512];
    let id = (DNS_ID.fetch_add(1, core::sync::atomic::Ordering::Relaxed) & 0xffff) as u16;
    pkt[0] = (id >> 8) as u8;
    pkt[1] = id as u8;
    pkt[2] = 0x01; // RD
    pkt[3] = 0x00;
    pkt[4] = 0;
    pkt[5] = 1; // qdcount
    let mut n = 12usize;
    let mut p = name;
    let mut total_len = 0usize;
    // split labels
    let mut label_start = 0usize;
    let mut i = 0usize;
    let full = name;
    while *p != 0 {
        if *p == b'.' {
            let ll = i - label_start;
            if ll == 0 || ll > 63 || n + ll + 1 >= 500 {
                return 0;
            }
            pkt[n] = ll as u8;
            n += 1;
            memcpy(pkt.as_mut_ptr().add(n), full.add(label_start), ll);
            n += ll;
            total_len += ll;
            label_start = i + 1;
        }
        i += 1;
        p = p.add(1);
    }
    let ll = i - label_start;
    if ll > 0 {
        if ll > 63 || n + ll + 1 >= 500 {
            return 0;
        }
        pkt[n] = ll as u8;
        n += 1;
        memcpy(pkt.as_mut_ptr().add(n), full.add(label_start), ll);
        n += ll;
        total_len += ll;
    }
    pkt[n] = 0;
    n += 1;
    pkt[n] = (qtype >> 8) as u8;
    pkt[n + 1] = qtype as u8;
    pkt[n + 2] = 0;
    pkt[n + 3] = 1; // IN
    n += 4;

    let mut port: u16 = 53;
    let penv = crate::stdlib::getenv(b"AIRLIBC_DNS_PORT\0".as_ptr());
    if !penv.is_null() {
        if let Some(p) = parse_uint(penv) {
            if p > 0 && p < 65536 {
                port = p as u16;
            }
        }
    }
    let fd = socket(AF_INET, SOCK_DGRAM, 0);
    if fd < 0 {
        return 0;
    }
    // 2 second timeout
    let tv = Timeval64 { tv_sec: 2, tv_usec: 0 };
    setsockopt(fd, SOL_SOCKET, SO_RCVTIMEO, &tv as *const _ as *const u8, 16);

    let mut server_idx = 0usize;
    let mut count = 0usize;
    while server_idx < nservers && count == 0 {
        let mut addr = SockAddrIn {
            sin_family: AF_INET as u16,
            sin_port: htons(port),
            sin_addr: u32::from_ne_bytes(ns[server_idx]),
            sin_zero: [0; 8],
        };
        let _ = addr;
        if sendto(fd, pkt.as_ptr(), n, 0, &addr as *const _ as *const u8, 16) < 0 {
            server_idx += 1;
            continue;
        }
        let mut resp = [0u8; 1500];
        let r = recvfrom(fd, resp.as_mut_ptr(), resp.len(), 0, core::ptr::null_mut(), core::ptr::null_mut());
        if r < 12 {
            server_idx += 1;
            continue;
        }
        let r = r as usize;
        let ancount = ((resp[6] as usize) << 8) | resp[7] as usize;
        let qdcount = ((resp[4] as usize) << 8) | resp[5] as usize;
        if ((resp[0] as u16) << 8 | resp[1] as u16) != id {
            server_idx += 1;
            continue;
        }
        let mut off = 12usize;
        // skip questions
        let mut q = 0usize;
        while q < qdcount && off < r {
            while off < r && resp[off] != 0 {
                if resp[off] & 0xc0 == 0xc0 {
                    off += 2;
                    break;
                }
                off += resp[off] as usize + 1;
            }
            if off < r && resp[off] == 0 {
                off += 1;
            }
            off += 4;
            q += 1;
        }
        let mut a = 0usize;
        while a < ancount && off + 10 <= r {
            // skip name
            while off < r {
                if resp[off] == 0 {
                    off += 1;
                    break;
                }
                if resp[off] & 0xc0 == 0xc0 {
                    off += 2;
                    break;
                }
                off += resp[off] as usize + 1;
            }
            if off + 10 > r {
                break;
            }
            let rtype = ((resp[off] as u16) << 8) | resp[off + 1] as u16;
            let rdlen = ((resp[off + 8] as usize) << 8) | resp[off + 9] as usize;
            off += 10;
            if off + rdlen > r {
                break;
            }
            if rtype == 1 && rdlen == 4 && count < 8 {
                out[count] = [resp[off], resp[off + 1], resp[off + 2], resp[off + 3]];
                count += 1;
            }
            off += rdlen;
            a += 1;
        }
        if count == 0 {
            server_idx += 1;
        }
    }
    sys::close(fd);
    let _ = total_len;
    count
}

unsafe fn resolve_v4(name: *const u8, out: &mut [[u8; 4]; 8]) -> usize {
    let mut ip = [0u8; 4];
    if inet_pton(AF_INET, name, ip.as_mut_ptr()) == 1 {
        out[0] = ip;
        return 1;
    }
    // "localhost" always resolves to loopback even without /etc/hosts.
    if strcmp(name, b"localhost\0".as_ptr()) == 0 {
        out[0] = [127, 0, 0, 1];
        return 1;
    }
    let n = hosts_lookup(name, out);
    if n > 0 {
        return n;
    }
    dns_query(name, 1, out)
}

#[no_mangle]
pub unsafe extern "C" fn getaddrinfo(
    node: *const u8,
    service: *const u8,
    hints: *const AddrInfo,
    res: *mut *mut AddrInfo,
) -> i32 {
    if res.is_null() {
        return EAI_FAIL;
    }
    *res = core::ptr::null_mut();
    let (family, socktype, proto, flags) = if hints.is_null() {
        (AF_UNSPEC, 0, 0, 0)
    } else {
        ((*hints).ai_family, (*hints).ai_socktype, (*hints).ai_protocol, (*hints).ai_flags)
    };
    let mut port: u16 = 0;
    if !service.is_null() {
        match service_port(service, socktype) {
            Some(p) => port = p,
            None => return EAI_SERVICE,
        }
    }
    let want_v4 = family == AF_UNSPEC || family == AF_INET;
    let want_v6 = family == AF_UNSPEC || family == AF_INET6;
    if family != AF_UNSPEC && family != AF_INET && family != AF_INET6 {
        return EAI_FAMILY;
    }
    let mut v4s = [[0u8; 4]; 8];
    let mut v4n = 0usize;
    if !node.is_null() && !(flags & AI_PASSIVE != 0 && *node == 0) {
        if flags & AI_NUMERICHOST != 0 {
            if want_v4 && inet_pton(AF_INET, node, v4s[0].as_mut_ptr()) == 1 {
                v4n = 1;
            } else if want_v4 && inet_pton(AF_INET6, node, v4s[0].as_mut_ptr()) == 1 {
                v4n = 0;
            } else {
                return EAI_NONAME;
            }
        } else if want_v4 {
            v4n = resolve_v4(node, &mut v4s);
        }
    } else if want_v4 {
        v4s[0] = if flags & AI_PASSIVE != 0 { [0, 0, 0, 0] } else { [127, 0, 0, 1] };
        v4n = 1;
    }
    if v4n == 0 {
        return EAI_NONAME;
    }
    let mut head: *mut AddrInfo = core::ptr::null_mut();
    let mut tail: *mut AddrInfo = core::ptr::null_mut();
    let types: &[i32] = if socktype != 0 {
        &[socktype]
    } else if socktype == 0 && proto == IPPROTO_UDP {
        &[SOCK_DGRAM]
    } else {
        &[SOCK_STREAM, SOCK_DGRAM, SOCK_RAW]
    };
    for i in 0..v4n {
        for &ty in types {
            let ai = calloc(1, core::mem::size_of::<AddrInfo>()) as *mut AddrInfo;
            if ai.is_null() {
                freeaddrinfo(head);
                return EAI_MEMORY;
            }
            let sa = calloc(1, core::mem::size_of::<SockAddrIn>()) as *mut SockAddrIn;
            if sa.is_null() {
                free(ai as *mut u8);
                freeaddrinfo(head);
                return EAI_MEMORY;
            }
            (*sa).sin_family = AF_INET as u16;
            (*sa).sin_port = htons(port);
            (*sa).sin_addr = u32::from_ne_bytes(v4s[i]);
            (*ai).ai_family = AF_INET;
            (*ai).ai_socktype = ty;
            (*ai).ai_protocol = if ty == SOCK_DGRAM { IPPROTO_UDP } else { IPPROTO_TCP };
            (*ai).ai_addrlen = 16;
            (*ai).ai_addr = sa as *mut u8;
            (*ai).ai_next = core::ptr::null_mut();
            if head.is_null() {
                head = ai;
                tail = ai;
            } else {
                (*tail).ai_next = ai;
                tail = ai;
            }
        }
    }
    let _ = want_v6;
    *res = head;
    0
}

#[no_mangle]
pub unsafe extern "C" fn freeaddrinfo(ai: *mut AddrInfo) {
    let mut p = ai;
    while !p.is_null() {
        let next = (*p).ai_next;
        if !(*p).ai_addr.is_null() {
            free((*p).ai_addr);
        }
        if !(*p).ai_canonname.is_null() {
            free((*p).ai_canonname);
        }
        free(p as *mut u8);
        p = next;
    }
}

#[no_mangle]
pub unsafe extern "C" fn gai_strerror(code: i32) -> *const u8 {
    let s: &'static [u8] = match code {
        0 => b"Success\0",
        -2 => b"Name or service not known\0",
        -3 => b"Temporary failure in name resolution\0",
        -4 => b"Non-recoverable failure in name resolution\0",
        -6 => b"Address family not supported\0",
        -7 => b"Socket type not supported\0",
        -8 => b"Service not supported\0",
        -10 => b"Memory allocation failure\0",
        -11 => b"System error\0",
        _ => b"Unknown error\0",
    };
    s.as_ptr()
}

#[repr(C)]
pub struct HostEnt {
    pub h_name: *mut u8,
    pub h_aliases: *mut *mut u8,
    pub h_addrtype: i32,
    pub h_length: i32,
    pub h_addr_list: *mut *mut u8,
}
static mut HOSTENTS: [HostEnt; 1] = [HostEnt {
    h_name: core::ptr::null_mut(),
    h_aliases: core::ptr::null_mut(),
    h_addrtype: 0,
    h_length: 0,
    h_addr_list: core::ptr::null_mut(),
}];
static mut HE_NAME: [u8; 256] = [0; 256];
static mut HE_ADDRS: [[u8; 4]; 8] = [[0; 4]; 8];
static mut HE_PTRS: [*mut u8; 9] = [core::ptr::null_mut(); 9];
static mut HE_ALIASES: [*mut u8; 1] = [core::ptr::null_mut()];

#[no_mangle]
pub unsafe extern "C" fn gethostbyname(name: *const u8) -> *mut HostEnt {
    let mut out = [[0u8; 4]; 8];
    let n = resolve_v4(name, &mut out);
    if n == 0 {
        // h_errno equivalent: set errno and return null
        set_errno(ENOENT);
        return core::ptr::null_mut();
    }
    let nl = strlen(name);
    let take = if nl > 255 { 255 } else { nl };
    memcpy(HE_NAME.as_mut_ptr(), name, take);
    HE_NAME[take] = 0;
    HE_PTRS[0] = HE_NAME.as_mut_ptr();
    let mut count = 0;
    while count < n && count < 8 {
        HE_ADDRS[count] = out[count];
        HE_PTRS[count] = HE_ADDRS[count].as_mut_ptr();
        count += 1;
    }
    HE_PTRS[count] = core::ptr::null_mut();
    HE_ALIASES[0] = core::ptr::null_mut();
    let he = &mut HOSTENTS[0];
    he.h_name = HE_NAME.as_mut_ptr();
    he.h_aliases = HE_ALIASES.as_mut_ptr();
    he.h_addrtype = AF_INET;
    he.h_length = 4;
    he.h_addr_list = HE_PTRS.as_mut_ptr();
    he as *mut HostEnt
}

#[no_mangle]
pub unsafe extern "C" fn gethostbyname2(name: *const u8, af: i32) -> *mut HostEnt {
    if af != AF_INET {
        // Only IPv4 records are returned by the resolver today.
        set_errno(EAFNOSUPPORT);
        return core::ptr::null_mut();
    }
    gethostbyname(name)
}

#[no_mangle]
pub unsafe extern "C" fn gethostname_net(name: *mut u8, len: usize) -> i32 {
    sys::gethostname(name, len)
}

#[no_mangle]
pub unsafe extern "C" fn if_nametoindex(_name: *const u8) -> u32 {
    1
}
