//! time.h: clocks, calendar conversion, strftime.

use crate::errno::*;
use crate::string::{memcpy, memset, strlen};
use crate::sys;

#[repr(C)]
#[derive(Clone, Copy)]
pub struct Tm {
    pub tm_sec: i32,
    pub tm_min: i32,
    pub tm_hour: i32,
    pub tm_mday: i32,
    pub tm_mon: i32,
    pub tm_year: i32,
    pub tm_wday: i32,
    pub tm_yday: i32,
    pub tm_isdst: i32,
    pub tm_gmtoff: i64,
    pub tm_zone: *const u8,
}

impl Tm {
    pub const fn zero() -> Tm {
        Tm {
            tm_sec: 0,
            tm_min: 0,
            tm_hour: 0,
            tm_mday: 0,
            tm_mon: 0,
            tm_year: 0,
            tm_wday: 0,
            tm_yday: 0,
            tm_isdst: 0,
            tm_gmtoff: 0,
            tm_zone: b"UTC\0".as_ptr(),
        }
    }
}

pub const CLOCK_REALTIME: i32 = 0;
pub const CLOCK_MONOTONIC: i32 = 1;

#[no_mangle]
pub unsafe extern "C" fn time(t: *mut i64) -> i64 {
    let mut ts = sys::Timespec { tv_sec: 0, tv_nsec: 0 };
    sys::clock_gettime(CLOCK_REALTIME, &mut ts);
    if !t.is_null() {
        *t = ts.tv_sec;
    }
    ts.tv_sec
}
#[no_mangle]
pub unsafe extern "C" fn clock() -> i64 {
    let mut ts = sys::Timespec { tv_sec: 0, tv_nsec: 0 };
    sys::clock_gettime(CLOCK_MONOTONIC, &mut ts);
    ts.tv_sec * 1000000 + ts.tv_nsec / 1000
}
pub const CLOCKS_PER_SEC: i64 = 1000000;
#[no_mangle]
pub unsafe extern "C" fn gettimeofday_ts(tv: *mut sys::Timeval, tz: *mut u8) -> i32 {
    sys::gettimeofday(tv, tz)
}
#[no_mangle]
pub unsafe extern "C" fn timespec_get(ts: *mut sys::Timespec, base: i32) -> i32 {
    if base == 1 {
        let _ = sys::clock_gettime(CLOCK_REALTIME, ts);
        1
    } else {
        0
    }
}
#[no_mangle]
pub unsafe extern "C" fn clock_gettime_clk(clk: i32, ts: *mut sys::Timespec) -> i32 {
    sys::clock_gettime(clk, ts)
}
#[no_mangle]
pub unsafe extern "C" fn sleep(secs: u32) -> u32 {
    let req = sys::Timespec { tv_sec: secs as i64, tv_nsec: 0 };
    let mut rem = sys::Timespec { tv_sec: 0, tv_nsec: 0 };
    if sys::nanosleep(&req, &mut rem) < 0 && get_errno() == EINTR {
        rem.tv_sec as u32
    } else {
        0
    }
}
#[no_mangle]
pub unsafe extern "C" fn usleep(usec: u32) -> i32 {
    let req = sys::Timespec {
        tv_sec: (usec / 1000000) as i64,
        tv_nsec: ((usec % 1000000) * 1000) as i64,
    };
    sys::nanosleep(&req, core::ptr::null_mut())
}
#[no_mangle]
pub unsafe extern "C" fn nanosleep_ts(req: *const sys::Timespec, rem: *mut sys::Timespec) -> i32 {
    sys::nanosleep(req, rem)
}
#[no_mangle]
pub unsafe extern "C" fn timegm(tm: *mut Tm) -> i64 {
    let y = (*tm).tm_year as i64 + 1900;
    let m = (*tm).tm_mon as i64;
    days_from_civil(y, m + 1, (*tm).tm_mday as i64) * 86400
        + (*tm).tm_hour as i64 * 3600
        + (*tm).tm_min as i64 * 60
        + (*tm).tm_sec as i64
}
#[no_mangle]
pub unsafe extern "C" fn mktime(tm: *mut Tm) -> i64 {
    let t = timegm(tm);
    // UTC only (no /etc/localtime database in the base image)
    let mut out = Tm::zero();
    gmtime_r(&t, &mut out);
    *tm = out;
    (*tm).tm_isdst = 0;
    t
}
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}
fn civil_from_days(z: i64) -> (i64, i32, i32) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m as i32, d as i32)
}
#[no_mangle]
pub unsafe extern "C" fn gmtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm {
    let mut secs = *t;
    let days = secs.div_euclid(86400);
    secs = secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    (*tm).tm_year = (y - 1900) as i32;
    (*tm).tm_mon = m - 1;
    (*tm).tm_mday = d;
    (*tm).tm_hour = (secs / 3600) as i32;
    (*tm).tm_min = ((secs % 3600) / 60) as i32;
    (*tm).tm_sec = (secs % 60) as i32;
    (*tm).tm_wday = (days + 4).rem_euclid(7) as i32;
    // day of year
    let jan1 = days_from_civil(y, 1, 1);
    (*tm).tm_yday = (days - jan1) as i32;
    (*tm).tm_isdst = 0;
    (*tm).tm_gmtoff = 0;
    (*tm).tm_zone = b"UTC\0".as_ptr();
    tm
}
static mut GM_TM: Tm = Tm::zero();
#[no_mangle]
pub unsafe extern "C" fn gmtime(t: *const i64) -> *mut Tm {
    gmtime_r(t, &raw mut GM_TM)
}
static mut LOC_TM: Tm = Tm::zero();
#[no_mangle]
pub unsafe extern "C" fn localtime(t: *const i64) -> *mut Tm {
    gmtime_r(t, &raw mut LOC_TM)
}
#[no_mangle]
pub unsafe extern "C" fn localtime_r(t: *const i64, tm: *mut Tm) -> *mut Tm {
    gmtime_r(t, tm)
}
#[no_mangle]
pub extern "C" fn difftime(t1: i64, t0: i64) -> f64 {
    (t1 - t0) as f64
}
#[no_mangle]
pub unsafe extern "C" fn ctime(t: *const i64) -> *mut u8 {
    asctime(localtime(t))
}
#[no_mangle]
pub unsafe extern "C" fn ctime_r(t: *const i64, buf: *mut u8) -> *mut u8 {
    let tm = localtime(t);
    let s = asctime(tm);
    let n = strlen(s);
    if n + 1 > 26 {
        return core::ptr::null_mut();
    }
    memcpy(buf, s, n + 1);
    buf
}
static mut ASCTIME_BUF: [u8; 32] = [0; 32];
unsafe fn put2(dst: *mut u8, v: i32) {
    let v = if v < 0 { 0 } else { v };
    *dst = b'0' + ((v / 10) % 10) as u8;
    *dst.add(1) = b'0' + (v % 10) as u8;
}
unsafe fn putn(dst: *mut u8, v: i64, width: usize) {
    let mut x = v;
    let mut i = width;
    while i > 0 {
        i -= 1;
        *dst.add(i) = b'0' + (x % 10) as u8;
        x /= 10;
    }
}
#[no_mangle]
pub unsafe extern "C" fn asctime(tm: *const Tm) -> *mut u8 {
    let days = [b"Sun", b"Mon", b"Tue", b"Wed", b"Thu", b"Fri", b"Sat"];
    let mons = [b"Jan", b"Feb", b"Mar", b"Apr", b"May", b"Jun", b"Jul", b"Aug", b"Sep", b"Oct", b"Nov", b"Dec"];
    let b = &mut *core::ptr::addr_of_mut!(ASCTIME_BUF);
    let wd = if (*tm).tm_wday < 0 || (*tm).tm_wday > 6 { 0 } else { (*tm).tm_wday as usize };
    let mo = if (*tm).tm_mon < 0 || (*tm).tm_mon > 11 { 0 } else { (*tm).tm_mon as usize };
    memcpy(b.as_mut_ptr(), days[wd].as_ptr(), 3);
    b[3] = b' ';
    memcpy(b.as_mut_ptr().add(4), mons[mo].as_ptr(), 3);
    b[7] = b' ';
    put2(b.as_mut_ptr().add(8), (*tm).tm_mday);
    b[10] = b' ';
    put2(b.as_mut_ptr().add(11), (*tm).tm_hour);
    b[13] = b':';
    put2(b.as_mut_ptr().add(14), (*tm).tm_min);
    b[16] = b':';
    put2(b.as_mut_ptr().add(17), (*tm).tm_sec);
    b[19] = b' ';
    putn(b.as_mut_ptr().add(20), (*tm).tm_year as i64 + 1900, 4);
    b[24] = b'\n';
    b[25] = 0;
    b.as_mut_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn strftime(s: *mut u8, max: usize, fmt: *const u8, tm: *const Tm) -> usize {
    let mut out = 0usize;
    let mut i = 0usize;
    let mons = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let mut tmp = [0u8; 64];
    while *fmt.add(i) != 0 {
        let c = *fmt.add(i);
        i += 1;
        if c != b'%' {
            if out + 1 < max {
                *s.add(out) = c;
            }
            out += 1;
            continue;
        }
        let spec = *fmt.add(i);
        i += 1;
        if spec == 0 {
            break;
        }
        let mut piece: &[u8] = b"";
        let mut numbuf = [0u8; 32];
        let mut numlen = 0usize;
        let mo = if (*tm).tm_mon < 0 || (*tm).tm_mon > 11 { 0 } else { (*tm).tm_mon as usize };
        let wd = if (*tm).tm_wday < 0 || (*tm).tm_wday > 6 { 0 } else { (*tm).tm_wday as usize };
        match spec {
            b'Y' => {
                putn(numbuf.as_mut_ptr(), (*tm).tm_year as i64 + 1900, 4);
                numlen = 4;
                piece = &numbuf[..numlen];
            }
            b'y' => {
                putn(numbuf.as_mut_ptr(), (((*tm).tm_year as i64 + 1900) % 100) as i64, 2);
                piece = &numbuf[..2];
            }
            b'm' => {
                put2(numbuf.as_mut_ptr(), (*tm).tm_mon + 1);
                piece = &numbuf[..2];
            }
            b'd' => {
                put2(numbuf.as_mut_ptr(), (*tm).tm_mday);
                piece = &numbuf[..2];
            }
            b'H' => {
                put2(numbuf.as_mut_ptr(), (*tm).tm_hour);
                piece = &numbuf[..2];
            }
            b'M' => {
                put2(numbuf.as_mut_ptr(), (*tm).tm_min);
                piece = &numbuf[..2];
            }
            b'S' => {
                put2(numbuf.as_mut_ptr(), (*tm).tm_sec);
                piece = &numbuf[..2];
            }
            b'j' => {
                putn(numbuf.as_mut_ptr(), (*tm).tm_yday as i64 + 1, 3);
                piece = &numbuf[..3];
            }
            b'a' => piece = days[wd].as_bytes(),
            b'b' | b'h' => piece = mons[mo].as_bytes(),
            b'F' => {
                putn(numbuf.as_mut_ptr(), (*tm).tm_year as i64 + 1900, 4);
                numbuf[4] = b'-';
                put2(numbuf.as_mut_ptr().add(5), (*tm).tm_mon + 1);
                numbuf[7] = b'-';
                put2(numbuf.as_mut_ptr().add(8), (*tm).tm_mday);
                piece = &numbuf[..10];
            }
            b'T' => {
                put2(numbuf.as_mut_ptr(), (*tm).tm_hour);
                numbuf[2] = b':';
                put2(numbuf.as_mut_ptr().add(3), (*tm).tm_min);
                numbuf[5] = b':';
                put2(numbuf.as_mut_ptr().add(6), (*tm).tm_sec);
                piece = &numbuf[..8];
            }
            b'Z' => piece = b"UTC",
            b'%' => piece = b"%",
            _ => piece = b"%",
        }
        let n = piece.len();
        for k in 0..n {
            if out + 1 < max {
                *s.add(out) = piece[k];
            }
            out += 1;
        }
        let _ = &mut tmp;
    }
    if max > 0 {
        let end = if out < max { out } else { max - 1 };
        *s.add(end) = 0;
    }
    if out >= max {
        0
    } else {
        out
    }
}
#[no_mangle]
pub unsafe extern "C" fn times(buf: *mut u8) -> i64 {
    // struct tms is 4 longs
    let p = buf as *mut i64;
    if !p.is_null() {
        for i in 0..4 {
            *p.add(i) = 0;
        }
    }
    clock()
}
#[no_mangle]
pub unsafe extern "C" fn tzset() {}
#[no_mangle]
pub unsafe extern "C" fn clock_gettime_res(clk: i32, ts: *mut sys::Timespec) -> i32 {
    sys::clock_getres(clk, ts)
}
#[no_mangle]
pub static mut timezone: i64 = 0;
#[no_mangle]
pub static mut daylight: i32 = 0;
#[no_mangle]
pub static mut tzname: [*const u8; 2] = [b"UTC\0".as_ptr(), b"UTC\0".as_ptr()];
#[allow(dead_code)]
fn unused_memset() {
    unsafe {
        let mut x = [0u8; 4];
        memset(x.as_mut_ptr(), 0, 4);
    }
}
