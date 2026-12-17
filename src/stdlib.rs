//! stdlib: conversion, environment, sorting, random, getopt.

use crate::errno::*;
use crate::malloc::{calloc, free, malloc, realloc};
use crate::start::environ;
use crate::string::{memcpy, memset, strcmp, strlen, strncmp};
use crate::sys;
use core::sync::atomic::{AtomicU32, Ordering};

#[no_mangle]
pub unsafe extern "C" fn atoi(s: *const u8) -> i32 {
    strtol(s, core::ptr::null_mut(), 10) as i32
}
#[no_mangle]
pub unsafe extern "C" fn atol(s: *const u8) -> i64 {
    strtol(s, core::ptr::null_mut(), 10)
}
#[no_mangle]
pub unsafe extern "C" fn atoll(s: *const u8) -> i64 {
    strtoll(s, core::ptr::null_mut(), 10)
}
#[no_mangle]
pub unsafe extern "C" fn atof(s: *const u8) -> f64 {
    strtod(s, core::ptr::null_mut())
}

pub unsafe fn strtol_inner(s: *const u8, endptr: *mut *const u8, base: i32, signed: bool, bits: u32) -> i64 {
    let mut p = s;
    while *p != 0 && crate::ctype::isspace(*p as i32) != 0 {
        p = p.add(1);
    }
    let mut neg = false;
    if *p == b'-' {
        neg = true;
        p = p.add(1);
    } else if *p == b'+' {
        p = p.add(1);
    }
    let mut b = base;
    if (b == 0 || b == 16) && *p == b'0' && (*p.add(1) == b'x' || *p.add(1) == b'X') {
        p = p.add(2);
        b = 16;
    } else if b == 0 && *p == b'0' {
        b = 8;
    } else if b == 0 {
        b = 10;
    }
    if b < 2 || b > 36 {
        set_errno(EINVAL);
        if !endptr.is_null() {
            *endptr = s;
        }
        return 0;
    }
    let start = p;
    let mut acc: u64 = 0;
    let mut overflow = false;
    let limit: u64 = if signed && bits == 64 { i64::MAX as u64 } else if bits == 64 { u64::MAX } else { i32::MAX as u64 };
    loop {
        let c = *p;
        let d = if c >= b'0' && c <= b'9' {
            (c - b'0') as u32
        } else if c >= b'a' && c <= b'z' {
            (c - b'a' + 10) as u32
        } else if c >= b'A' && c <= b'Z' {
            (c - b'A' + 10) as u32
        } else {
            99
        };
        if d >= b as u32 {
            break;
        }
        let limit_here = if neg { limit + 1 } else { limit };
        if acc > (limit_here - d as u64) / b as u64 {
            overflow = true;
        } else {
            acc = acc * b as u64 + d as u64;
        }
        p = p.add(1);
    }
    if !endptr.is_null() {
        *endptr = if p == start { s } else { p };
    }
    if overflow {
        set_errno(ERANGE);
        return if neg { i64::MIN } else if signed { i64::MAX } else { -1 };
    }
    if signed {
        if neg {
            -(acc as i64)
        } else {
            acc as i64
        }
    } else if neg {
        -((acc as i64) as i64)
    } else {
        acc as i64
    }
}

#[no_mangle]
pub unsafe extern "C" fn strtol(s: *const u8, endptr: *mut *const u8, base: i32) -> i64 {
    strtol_inner(s, endptr, base, true, 64)
}
#[no_mangle]
pub unsafe extern "C" fn strtoll(s: *const u8, endptr: *mut *const u8, base: i32) -> i64 {
    strtol_inner(s, endptr, base, true, 64)
}
#[no_mangle]
pub unsafe extern "C" fn strtoul(s: *const u8, endptr: *mut *const u8, base: i32) -> u64 {
    strtol_inner(s, endptr, base, false, 64) as u64
}
#[no_mangle]
pub unsafe extern "C" fn strtoull(s: *const u8, endptr: *mut *const u8, base: i32) -> u64 {
    strtol_inner(s, endptr, base, false, 64) as u64
}
#[no_mangle]
pub unsafe extern "C" fn atoq(s: *const u8) -> f64 {
    atof(s)
}

pub unsafe fn strtod_inner(s: *const u8, endptr: *mut *const u8) -> f64 {
    let mut p = s;
    while *p != 0 && crate::ctype::isspace(*p as i32) != 0 {
        p = p.add(1);
    }
    let mut neg = false;
    if *p == b'-' {
        neg = true;
        p = p.add(1);
    } else if *p == b'+' {
        p = p.add(1);
    }
    // inf / nan
    if strncasecmp_local(p, b"inf", 3) {
        p = p.add(3);
        if strncasecmp_local(p, b"inity", 5) {
            p = p.add(5);
        }
        if !endptr.is_null() {
            *endptr = p;
        }
        return if neg { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    if strncasecmp_local(p, b"nan", 3) {
        p = p.add(3);
        if *p == b'(' {
            let mut q = p.add(1);
            while *q != 0 && *q != b')' {
                q = q.add(1);
            }
            if *q == b')' {
                p = q.add(1);
            }
        }
        if !endptr.is_null() {
            *endptr = p;
        }
        return f64::NAN;
    }
    let mut mant: f64 = 0.0;
    let mut digits = 0;
    let mut any = false;
    while *p >= b'0' && *p <= b'9' {
        mant = mant * 10.0 + (*p - b'0') as f64;
        digits += 1;
        any = true;
        p = p.add(1);
    }
    let mut exp: i32 = 0;
    if *p == b'.' {
        p = p.add(1);
        while *p >= b'0' && *p <= b'9' {
            mant = mant * 10.0 + (*p - b'0') as f64;
            exp -= 1;
            any = true;
            p = p.add(1);
        }
    }
    if !any {
        if !endptr.is_null() {
            *endptr = s;
        }
        return 0.0;
    }
    let base_save = p;
    if *p == b'e' || *p == b'E' {
        let mut q = p.add(1);
        let mut eneg = false;
        if *q == b'+' {
            q = q.add(1);
        } else if *q == b'-' {
            eneg = true;
            q = q.add(1);
        }
        if *q >= b'0' && *q <= b'9' {
            let mut e = 0i32;
            while *q >= b'0' && *q <= b'9' {
                if e < 100000 {
                    e = e * 10 + (*q - b'0') as i32;
                }
                q = q.add(1);
            }
            exp += if eneg { -e } else { e };
            p = q;
        } else {
            p = base_save;
        }
    }
    let _ = digits;
    let mut val = mant;
    if exp != 0 {
        val *= crate::math::pow(10.0, exp as f64);
    }
    if !endptr.is_null() {
        *endptr = p;
    }
    if neg {
        -val
    } else {
        val
    }
}
unsafe fn strncasecmp_local(a: *const u8, b: &[u8], n: usize) -> bool {
    let mut i = 0;
    while i < n {
        let x = *a.add(i);
        let y = b[i];
        let xl = if x >= b'A' && x <= b'Z' { x + 32 } else { x };
        if xl != y {
            return false;
        }
        i += 1;
    }
    true
}
#[no_mangle]
pub unsafe extern "C" fn strtod(s: *const u8, endptr: *mut *const u8) -> f64 {
    strtod_inner(s, endptr)
}
#[no_mangle]
pub unsafe extern "C" fn strtof(s: *const u8, endptr: *mut *const u8) -> f32 {
    strtod_inner(s, endptr) as f32
}
#[no_mangle]
pub unsafe extern "C" fn strtold(s: *const u8, endptr: *mut *const u8) -> f64 {
    strtod_inner(s, endptr)
}

#[no_mangle]
pub extern "C" fn abs(x: i32) -> i32 {
    if x < 0 { -x } else { x }
}
#[no_mangle]
pub extern "C" fn labs(x: i64) -> i64 {
    if x < 0 { -x } else { x }
}
#[no_mangle]
pub extern "C" fn llabs(x: i64) -> i64 {
    if x < 0 { -x } else { x }
}
#[repr(C)]
pub struct Div {
    pub quot: i32,
    pub rem: i32,
}
#[no_mangle]
pub extern "C" fn div(a: i32, b: i32) -> Div {
    Div { quot: a / b, rem: a % b }
}
#[repr(C)]
pub struct Ldiv {
    pub quot: i64,
    pub rem: i64,
}
#[no_mangle]
pub extern "C" fn ldiv(a: i64, b: i64) -> Ldiv {
    Ldiv { quot: a / b, rem: a % b }
}
#[no_mangle]
pub extern "C" fn lldiv(a: i64, b: i64) -> Ldiv {
    ldiv(a, b)
}

// ---- environment -----------------------------------------------------------

unsafe fn env_count() -> usize {
    let mut n = 0;
    if environ.is_null() {
        return 0;
    }
    while !(*environ.add(n)).is_null() {
        n += 1;
    }
    n
}
unsafe fn env_name_eq(entry: *const u8, name: *const u8, nlen: usize) -> bool {
    let mut i = 0;
    while i < nlen {
        if *entry.add(i) == 0 || *entry.add(i) != *name.add(i) {
            return false;
        }
        i += 1;
    }
    *entry.add(nlen) == b'='
}
#[no_mangle]
pub unsafe extern "C" fn getenv(name: *const u8) -> *mut u8 {
    if name.is_null() || environ.is_null() {
        return core::ptr::null_mut();
    }
    let nlen = strlen(name);
    if nlen == 0 {
        return core::ptr::null_mut();
    }
    let n = env_count();
    let mut i = 0;
    while i < n {
        let e = *environ.add(i);
        if env_name_eq(e, name, nlen) {
            return e.add(nlen + 1) as *mut u8;
        }
        i += 1;
    }
    core::ptr::null_mut()
}
#[no_mangle]
pub unsafe extern "C" fn setenv(name: *const u8, value: *const u8, overwrite: i32) -> i32 {
    let nlen = strlen(name);
    if nlen == 0 || crate::string::strchr(name, b'=' as i32) != core::ptr::null() {
        set_errno(EINVAL);
        return -1;
    }
    let vlen = strlen(value);
    let n = env_count();
    let mut found = usize::MAX;
    let mut i = 0;
    while i < n {
        if env_name_eq(*environ.add(i), name, nlen) {
            found = i;
            break;
        }
        i += 1;
    }
    if found != usize::MAX && overwrite == 0 {
        return 0;
    }
    let newlen = nlen + 1 + vlen + 1;
    let newp = malloc(newlen);
    if newp.is_null() {
        return -1;
    }
    memcpy(newp, name, nlen);
    *newp.add(nlen) = b'=';
    memcpy(newp.add(nlen + 1), value, vlen + 1);
    if found != usize::MAX {
        free(*environ.add(found) as *mut u8);
        *environ.add(found) = newp;
        return 0;
    }
    let newarr = malloc((n + 2) * core::mem::size_of::<*const u8>()) as *mut *const u8;
    if newarr.is_null() {
        free(newp);
        return -1;
    }
    let mut j = 0;
    while j < n {
        *newarr.add(j) = *environ.add(j);
        j += 1;
    }
    *newarr.add(n) = newp;
    *newarr.add(n + 1) = core::ptr::null();
    environ = newarr as *mut *const u8;
    0
}
#[no_mangle]
pub unsafe extern "C" fn unsetenv(name: *const u8) -> i32 {
    let nlen = strlen(name);
    if nlen == 0 || crate::string::strchr(name, b'=' as i32) != core::ptr::null() {
        set_errno(EINVAL);
        return -1;
    }
    let n = env_count();
    let mut i = 0;
    let mut w = 0;
    while i < n {
        let e = *environ.add(i);
        if env_name_eq(e, name, nlen) {
            free(e as *mut u8);
        } else {
            *environ.add(w) = e;
            w += 1;
        }
        i += 1;
    }
    *environ.add(w) = core::ptr::null();
    0
}
#[no_mangle]
pub unsafe extern "C" fn putenv(s: *mut u8) -> i32 {
    let eq = crate::string::strchr(s, b'=' as i32);
    if eq.is_null() {
        return -1;
    }
    let nlen = eq as usize - s as usize;
    let namebuf = malloc(nlen + 1);
    if namebuf.is_null() {
        return -1;
    }
    memcpy(namebuf, s, nlen);
    *namebuf.add(nlen) = 0;
    let r = setenv(namebuf, eq.add(1), 1);
    free(namebuf);
    r
}
#[no_mangle]
pub unsafe extern "C" fn clearenv() -> i32 {
    let arr = malloc(core::mem::size_of::<*const u8>()) as *mut *const u8;
    if arr.is_null() {
        return -1;
    }
    *arr = core::ptr::null();
    environ = arr as *mut *const u8;
    0
}

// ---- sorting and searching -------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn qsort(
    base: *mut u8,
    nmemb: usize,
    size: usize,
    compar: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
) {
    let Some(cmp) = compar else { return };
    if size == 0 || nmemb < 2 {
        return;
    }
    // heapsort: no recursion, no allocation.
    unsafe fn sift(base: *mut u8, start: usize, end: usize, size: usize, cmp: unsafe extern "C" fn(*const u8, *const u8) -> i32) {
        let mut root = start;
        loop {
            let child = root * 2 + 1;
            if child >= end {
                break;
            }
            let mut swap = root;
            if cmp(base.add(child * size), base.add(swap * size)) > 0 {
                swap = child;
            }
            if child + 1 < end && cmp(base.add((child + 1) * size), base.add(swap * size)) > 0 {
                swap = child + 1;
            }
            if swap == root {
                break;
            }
            let a = base.add(root * size);
            let b = base.add(swap * size);
            let mut i = 0;
            while i < size {
                let t = *a.add(i);
                *a.add(i) = *b.add(i);
                *b.add(i) = t;
                i += 1;
            }
            root = swap;
        }
    }
    let mut start = nmemb / 2;
    loop {
        if start == 0 {
            break;
        }
        start -= 1;
        sift(base, start, nmemb, size, cmp);
    }
    let mut end = nmemb;
    while end > 1 {
        end -= 1;
        let a = base;
        let b = base.add(end * size);
        let mut i = 0;
        while i < size {
            let t = *a.add(i);
            *a.add(i) = *b.add(i);
            *b.add(i) = t;
            i += 1;
        }
        sift(base, 0, end, size, cmp);
    }
}

#[no_mangle]
pub unsafe extern "C" fn bsearch(
    key: *const u8,
    base: *const u8,
    nmemb: usize,
    size: usize,
    compar: Option<unsafe extern "C" fn(*const u8, *const u8) -> i32>,
) -> *mut u8 {
    let Some(cmp) = compar else { return core::ptr::null_mut() };
    let mut lo = 0usize;
    let mut hi = nmemb;
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        let elem = base.add(mid * size);
        let r = cmp(key, elem);
        if r == 0 {
            return elem as *mut u8;
        } else if r < 0 {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    core::ptr::null_mut()
}

// ---- random ----------------------------------------------------------------

static SEED: AtomicU32 = AtomicU32::new(1);
#[no_mangle]
pub extern "C" fn srand(seed: u32) {
    SEED.store(seed, Ordering::Relaxed);
}
#[no_mangle]
pub extern "C" fn rand() -> i32 {
    let mut s = SEED.load(Ordering::Relaxed);
    s = s.wrapping_mul(1103515245).wrapping_add(12345);
    SEED.store(s, Ordering::Relaxed);
    ((s >> 16) & 0x7fff) as i32
}
#[no_mangle]
pub extern "C" fn random() -> i64 {
    rand() as i64
}
#[no_mangle]
pub extern "C" fn srandom(seed: u32) {
    srand(seed)
}
#[no_mangle]
pub extern "C" fn arc4random() -> u32 {
    let mut v = 0u32;
    unsafe {
        sys::getrandom(&mut v as *mut u32 as *mut u8, 4, 0);
    }
    v
}
#[no_mangle]
pub extern "C" fn arc4random_uniform(upper: u32) -> u32 {
    if upper < 2 {
        return 0;
    }
    let lim = u32::MAX - (u32::MAX % upper);
    loop {
        let r = arc4random();
        if r < lim {
            return r % upper;
        }
    }
}

// ---- system and temporary files -------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn system(cmd: *const u8) -> i32 {
    if cmd.is_null() {
        return 1;
    }
    let pid = sys::fork();
    if pid < 0 {
        return -1;
    }
    if pid == 0 {
        let sh = b"/bin/sh\0";
        let c = b"-c\0";
        let argv = [sh.as_ptr(), c.as_ptr(), cmd, core::ptr::null()];
        sys::execve(sh.as_ptr(), argv.as_ptr(), environ as *const *const u8);
        sys::_exit(127);
    }
    let mut status = 0i32;
    if sys::waitpid(pid, &mut status, 0) < 0 {
        return -1;
    }
    (status >> 8) & 0xff
}

static TMP_COUNTER: AtomicU32 = AtomicU32::new(1);
#[no_mangle]
pub unsafe extern "C" fn mkstemp(template: *mut u8) -> i32 {
    let n = strlen(template);
    if n < 6 {
        set_errno(EINVAL);
        return -1;
    }
    let alpha = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut attempt = 0;
    while attempt < 100 {
        let c = TMP_COUNTER.fetch_add(1, Ordering::Relaxed) as usize + attempt;
        let base = n - 6;
        let mut v = c;
        for i in 0..6 {
            *template.add(base + i) = alpha[v % alpha.len()];
            v = v / alpha.len() + i;
        }
        let fd = sys::open(template, sys::O_RDWR | sys::O_CREAT | sys::O_EXCL, 0o600);
        if fd >= 0 {
            return fd;
        }
        attempt += 1;
    }
    -1
}
#[no_mangle]
pub unsafe extern "C" fn mkdtemp(template: *mut u8) -> *mut u8 {
    let n = strlen(template);
    if n < 6 {
        set_errno(EINVAL);
        return core::ptr::null_mut();
    }
    let alpha = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut attempt = 0;
    while attempt < 100 {
        let c = TMP_COUNTER.fetch_add(1, Ordering::Relaxed) as usize + attempt;
        let base = n - 6;
        let mut v = c;
        for i in 0..6 {
            *template.add(base + i) = alpha[v % alpha.len()];
            v = v / alpha.len() + i;
        }
        if sys::mkdir(template, 0o700) == 0 {
            return template;
        }
        attempt += 1;
    }
    core::ptr::null_mut()
}
#[no_mangle]
pub unsafe extern "C" fn mkstemp64(template: *mut u8) -> i32 {
    mkstemp(template)
}
#[no_mangle]
pub unsafe extern "C" fn realpath(path: *const u8, resolved: *mut u8) -> *mut u8 {
    // Walk the path component by component, resolving symlinks and "..".
    let mut stack = [0u8; 4096];
    let mut stack_len = 0usize;
    let mut full = [0u8; 4096];
    let mut flen = 0usize;
    if *path != b'/' {
        if sys::getcwd(full.as_mut_ptr(), full.len()).is_null() {
            return core::ptr::null_mut();
        }
        flen = strlen(full.as_ptr());
    } else {
        full[0] = b'/';
        flen = 1;
    }
    let mut i = 0usize;
    let mut links = 0usize;
    loop {
        // skip slashes
        while *path.add(i) == b'/' {
            i += 1;
        }
        if *path.add(i) == 0 {
            break;
        }
        let start = i;
        while *path.add(i) != 0 && *path.add(i) != b'/' {
            i += 1;
        }
        let comp_len = i - start;
        let comp = path.add(start);
        if comp_len == 1 && *comp == b'.' {
            continue;
        }
        if comp_len == 2 && *comp == b'.' && *comp.add(1) == b'.' {
            if flen > 1 {
                flen -= 1;
                while flen > 1 && full[flen - 1] != b'/' {
                    flen -= 1;
                }
                if flen > 1 && full[flen - 1] == b'/' {
                    flen -= 1;
                }
                if flen == 0 {
                    full[0] = b'/';
                    flen = 1;
                }
            }
            let _ = &mut stack;
            let _ = stack_len;
            continue;
        }
        let old_flen = flen;
        if flen > 1 && full[flen - 1] != b'/' {
            full[flen] = b'/';
            flen += 1;
        }
        if flen + comp_len >= full.len() - 1 {
            set_errno(ENAMETOOLONG);
            return core::ptr::null_mut();
        }
        memcpy(full.as_mut_ptr().add(flen), comp, comp_len);
        flen += comp_len;
        full[flen] = 0;
        let mut st = sys::Stat::zero();
        if sys::lstat(full.as_ptr(), &mut st) < 0 {
            return core::ptr::null_mut();
        }
        if (st.st_mode & sys::S_IFMT) == sys::S_IFLNK {
            links += 1;
            if links > 40 {
                set_errno(ELOOP);
                return core::ptr::null_mut();
            }
            let mut target = [0u8; 4096];
            let n = sys::readlink(full.as_ptr(), target.as_mut_ptr(), target.len() - 1);
            if n < 0 {
                return core::ptr::null_mut();
            }
            target[n as usize] = 0;
            if target[0] == b'/' {
                full[0] = b'/';
                flen = 1;
            } else {
                flen = old_flen;
                if flen == 0 {
                    full[0] = b'/';
                    flen = 1;
                }
                full[flen] = 0;
            }
            // re-run the target's components by splicing them before the rest
            // of path: simplest correct route is to recursively resolve and
            // restart; here prepend target into a scratch and continue.
            let rest_len = strlen(path.add(i));
            let mut joined = [0u8; 4096];
            let tn = n as usize;
            if tn + rest_len + 2 >= joined.len() {
                set_errno(ENAMETOOLONG);
                return core::ptr::null_mut();
            }
            memcpy(joined.as_mut_ptr(), target.as_ptr(), tn);
            joined[tn] = b'/';
            memcpy(joined.as_mut_ptr().add(tn + 1), path.add(i), rest_len + 1);
            let mut result = [0u8; 4096];
            let r = realpath(joined.as_ptr(), result.as_mut_ptr());
            if r.is_null() {
                return core::ptr::null_mut();
            }
            let rlen = strlen(result.as_ptr());
            if resolved.is_null() {
                let p = malloc(rlen + 1);
                if p.is_null() {
                    return core::ptr::null_mut();
                }
                memcpy(p, result.as_ptr(), rlen + 1);
                return p;
            }
            memcpy(resolved, result.as_ptr(), rlen + 1);
            return resolved;
        }
    }
    if flen == 0 {
        full[0] = b'/';
        flen = 1;
    }
    full[flen] = 0;
    if resolved.is_null() {
        let p = malloc(flen + 1);
        if p.is_null() {
            return core::ptr::null_mut();
        }
        memcpy(p, full.as_ptr(), flen + 1);
        return p;
    }
    memcpy(resolved, full.as_ptr(), flen + 1);
    resolved
}
#[no_mangle]
pub unsafe extern "C" fn canonicalize_file_name(path: *const u8) -> *mut u8 {
    realpath(path, core::ptr::null_mut())
}

// ---- getopt ----------------------------------------------------------------

#[no_mangle]
pub static mut optarg: *mut u8 = core::ptr::null_mut();
#[no_mangle]
pub static mut optind: i32 = 1;
#[no_mangle]
pub static mut opterr: i32 = 1;
#[no_mangle]
pub static mut optopt: i32 = 0;
static mut GETOPT_POS: usize = 1;

#[no_mangle]
pub unsafe extern "C" fn getopt(argc: i32, argv: *const *mut u8, optstring: *const u8) -> i32 {
    if optind <= 0 {
        optind = 1;
        GETOPT_POS = 1;
    }
    if optind >= argc {
        return -1;
    }
    let arg = *argv.add(optind as usize);
    if arg.is_null() || *arg != b'-' || *arg.add(1) == 0 {
        return -1;
    }
    if *arg.add(1) == b'-' && *arg.add(2) == 0 {
        optind += 1;
        return -1;
    }
    if GETOPT_POS == 0 {
        GETOPT_POS = 1;
    }
    let c = *arg.add(GETOPT_POS);
    let next = *arg.add(GETOPT_POS + 1);
    GETOPT_POS += 1;
    if next == 0 {
        optind += 1;
        GETOPT_POS = 1;
    }
    let mut i = 0usize;
    if *optstring == b':' {
        i = 1;
    }
    while *optstring.add(i) != 0 {
        if *optstring.add(i) == c {
            let takes_arg = *optstring.add(i + 1) == b':';
            if takes_arg {
                if GETOPT_POS == 1 {
                    if optind >= argc {
                        optopt = c as i32;
                        return if *optstring == b':' { b':' as i32 } else { b'?' as i32 };
                    }
                    optarg = *argv.add(optind as usize);
                    optind += 1;
                } else {
                    optarg = arg.add(GETOPT_POS);
                    optind += 1;
                    GETOPT_POS = 1;
                }
            }
            return c as i32;
        }
        i += 1;
    }
    optopt = c as i32;
    b'?' as i32
}
#[no_mangle]
pub unsafe extern "C" fn getopt_long(
    argc: i32,
    argv: *const *mut u8,
    optstring: *const u8,
    _longopts: *const u8,
    _longindex: *mut i32,
) -> i32 {
    getopt(argc, argv, optstring)
}
#[no_mangle]
pub unsafe extern "C" fn getenv_s(_s: *mut usize, _v: *mut u8, _n: usize, _name: *const u8) -> i32 {
    0
}
