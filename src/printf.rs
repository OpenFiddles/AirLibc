//! printf family and sscanf, with x86_64 SysV variadic entry stubs.

use crate::errno::*;
use crate::stdio::{FILE, stdout, vfprintf_fd};
use crate::string::{memcpy, memset, strlen};

#[repr(C)]
pub struct VaList {
    pub gp_offset: u32,
    pub fp_offset: u32,
    pub overflow_arg_area: *mut u8,
    pub reg_save_area: *mut u8,
}

impl VaList {
    pub unsafe fn gp(&mut self) -> u64 {
        let v = if self.gp_offset <= 40 {
            let p = self.reg_save_area.add(self.gp_offset as usize) as *const u64;
            self.gp_offset += 8;
            *p
        } else {
            let p = self.overflow_arg_area as *const u64;
            self.overflow_arg_area = self.overflow_arg_area.add(8);
            *p
        };
        v
    }
    pub unsafe fn ptr(&mut self) -> *mut u8 {
        self.gp() as *mut u8
    }
    pub unsafe fn fp(&mut self) -> f64 {
        let v = if self.fp_offset <= 160 {
            let p = self.reg_save_area.add(self.fp_offset as usize) as *const f64;
            self.fp_offset += 16;
            *p
        } else {
            let p = self.overflow_arg_area as *const f64;
            self.overflow_arg_area = self.overflow_arg_area.add(8);
            *p
        };
        v
    }
}

macro_rules! va_stub {
    ($name:literal, $helper:literal, $gp:literal, $argsetup:literal) => {
        core::arch::global_asm!(concat!(
            ".section .text\n.globl ", $name, "\n.type ", $name, ", @function\n",
            $name, ":\n",
            "    sub rsp, 232\n",
            "    mov [rsp+0], rdi\n    mov [rsp+8], rsi\n    mov [rsp+16], rdx\n",
            "    mov [rsp+24], rcx\n    mov [rsp+32], r8\n    mov [rsp+40], r9\n",
            "    movups [rsp+48], xmm0\n    movups [rsp+64], xmm1\n",
            "    movups [rsp+80], xmm2\n    movups [rsp+96], xmm3\n",
            "    movups [rsp+112], xmm4\n    movups [rsp+128], xmm5\n",
            "    movups [rsp+144], xmm6\n    movups [rsp+160], xmm7\n",
            "    mov dword ptr [rsp+176], ", stringify!($gp), "\n",
            "    mov dword ptr [rsp+180], 48\n",
            "    lea rax, [rsp+240]\n    mov [rsp+184], rax\n",
            "    mov [rsp+192], rsp\n",
            $argsetup,
            "    call ", $helper, "\n",
            "    add rsp, 232\n",
            "    ret\n",
            ".size ", $name, ", .-", $name, "\n",
            ".section .note.GNU-stack,\"\",@progbits\n"
        ));
    };
}

// printf(fmt, ...) -> helper(fmt, va)
va_stub!(
    "printf",
    "__air_printf",
    8,
    "    mov rdi, [rsp+0]\n    lea rsi, [rsp+176]\n"
);
// fprintf(FILE*, fmt, ...) -> helper(file, fmt, va)
va_stub!(
    "fprintf",
    "__air_fprintf",
    16,
    "    mov rdi, [rsp+0]\n    mov rsi, [rsp+8]\n    lea rdx, [rsp+176]\n"
);
// sprintf(buf, fmt, ...) -> helper(buf, fmt, va)
va_stub!(
    "sprintf",
    "__air_sprintf",
    16,
    "    mov rdi, [rsp+0]\n    mov rsi, [rsp+8]\n    lea rdx, [rsp+176]\n"
);
// snprintf(buf, size, fmt, ...) -> helper(buf, size, fmt, va)
va_stub!(
    "snprintf",
    "__air_snprintf",
    24,
    "    mov rdi, [rsp+0]\n    mov rsi, [rsp+8]\n    mov rdx, [rsp+16]\n    lea rcx, [rsp+176]\n"
);
// dprintf(fd, fmt, ...) -> helper(fd, fmt, va)
va_stub!(
    "dprintf",
    "__air_dprintf",
    16,
    "    mov edi, [rsp+0]\n    mov rsi, [rsp+8]\n    lea rdx, [rsp+176]\n"
);
// asprintf(char **strp, fmt, ...) -> helper(strp, fmt, va)
va_stub!(
    "asprintf",
    "__air_asprintf",
    16,
    "    mov rdi, [rsp+0]\n    mov rsi, [rsp+8]\n    lea rdx, [rsp+176]\n"
);
// sscanf(str, fmt, ...) -> helper(str, fmt, va)
va_stub!(
    "sscanf",
    "__air_sscanf",
    16,
    "    mov rdi, [rsp+0]\n    mov rsi, [rsp+8]\n    lea rdx, [rsp+176]\n"
);
// fscanf(FILE*, fmt, ...) -> helper(file, fmt, va)
va_stub!(
    "fscanf",
    "__air_fscanf",
    16,
    "    mov rdi, [rsp+0]\n    mov rsi, [rsp+8]\n    lea rdx, [rsp+176]\n"
);
// scanf(fmt, ...) -> helper(fmt, va)
va_stub!(
    "scanf",
    "__air_scanf",
    8,
    "    mov rdi, [rsp+0]\n    lea rsi, [rsp+176]\n"
);

#[derive(Default, Clone, Copy)]
struct Flags {
    left: bool,
    plus: bool,
    space: bool,
    alt: bool,
    zero: bool,
}

unsafe fn emit_uint(mut v: u64, base: u32, upper: bool, out: &mut [u8; 64]) -> usize {
    let digits: &[u8] = if upper {
        b"0123456789ABCDEF"
    } else {
        b"0123456789abcdef"
    };
    let mut tmp = [0u8; 64];
    let mut n = 0usize;
    if v == 0 {
        tmp[0] = b'0';
        n = 1;
    } else {
        while v > 0 {
            tmp[n] = digits[(v % base as u64) as usize];
            v /= base as u64;
            n += 1;
        }
    }
    for i in 0..n {
        out[i] = tmp[n - 1 - i];
    }
    n
}

pub unsafe fn vformat(fmt: *const u8, ap: *mut VaList, emit: &mut dyn FnMut(&[u8])) -> i32 {
    let ap = &mut *ap;
    let mut count = 0i32;
    let mut i = 0usize;
    let mut buf = [0u8; 128];
    while *fmt.add(i) != 0 {
        let c = *fmt.add(i);
        if c != b'%' {
            emit(core::slice::from_raw_parts(fmt.add(i), 1));
            count += 1;
            i += 1;
            continue;
        }
        i += 1;
        if *fmt.add(i) == 0 {
            break;
        }
        if *fmt.add(i) == b'%' {
            emit(b"%");
            count += 1;
            i += 1;
            continue;
        }
        let mut fl = Flags::default();
        loop {
            match *fmt.add(i) {
                b'-' => fl.left = true,
                b'+' => fl.plus = true,
                b' ' => fl.space = true,
                b'#' => fl.alt = true,
                b'0' => fl.zero = true,
                _ => break,
            }
            i += 1;
        }
        let mut width: i32 = 0;
        if *fmt.add(i) == b'*' {
            width = ap.gp() as i32;
            if width < 0 {
                fl.left = true;
                width = -width;
            }
            i += 1;
        } else {
            while *fmt.add(i) >= b'0' && *fmt.add(i) <= b'9' {
                width = width * 10 + (*fmt.add(i) - b'0') as i32;
                i += 1;
            }
        }
        let mut prec: i32 = -1;
        if *fmt.add(i) == b'.' {
            i += 1;
            prec = 0;
            if *fmt.add(i) == b'*' {
                prec = ap.gp() as i32;
                if prec < 0 {
                    prec = -1;
                }
                i += 1;
            } else {
                while *fmt.add(i) >= b'0' && *fmt.add(i) <= b'9' {
                    prec = prec * 10 + (*fmt.add(i) - b'0') as i32;
                    i += 1;
                }
            }
        }
        let mut len = 0;
        loop {
            match *fmt.add(i) {
                b'h' => {
                    len = if len == 1 { 2 } else { 1 };
                    i += 1;
                }
                b'l' => {
                    len = if len == 2 { 4 } else { 3 };
                    i += 1;
                }
                b'z' | b't' | b'j' => {
                    len = 3;
                    i += 1;
                }
                b'L' => {
                    len = 4;
                    i += 1;
                }
                _ => break,
            }
        }
        let spec = *fmt.add(i);
        i += 1;

        let mut pad = |n: usize, ch: u8, emit: &mut dyn FnMut(&[u8]), count: &mut i32| {
            let mut k = 0;
            let arr = [ch; 64];
            while k < n {
                let m = if n - k > 64 { 64 } else { n - k };
                emit(&arr[..m]);
                *count += m as i32;
                k += m;
            }
        };

        match spec {
            b'd' | b'i' => {
                let v: i64 = match len {
                    1 => ap.gp() as i8 as i64,
                    2 => ap.gp() as i16 as i64,
                    0 => ap.gp() as i32 as i64,
                    _ => ap.gp() as i64,
                };
                let neg = v < 0;
                let mag: u64 = if neg {
                    (v as i128).unsigned_abs() as u64
                } else {
                    v as u64
                };
                let mut num = [0u8; 64];
                let mut n = emit_uint(mag, 10, false, &mut num);
                if prec == 0 && mag == 0 {
                    n = 0;
                }
                let mut zeros = if prec > n as i32 { (prec - n as i32) as usize } else { 0 };
                let sign = if neg {
                    b'-'
                } else if fl.plus {
                    b'+'
                } else if fl.space {
                    b' '
                } else {
                    0
                };
                let total = n + zeros + if sign != 0 { 1 } else { 0 };
                let w = if width > total as i32 { width as usize } else { 0 };
                if !fl.left && !fl.zero {
                    pad(w.saturating_sub(total), b' ', emit, &mut count);
                }
                if sign != 0 {
                    emit(&[sign]);
                    count += 1;
                }
                if !fl.left && fl.zero {
                    let z = w.saturating_sub(total);
                    pad(z, b'0', emit, &mut count);
                    zeros = 0;
                }
                let _ = &mut zeros;
                pad(zeros, b'0', emit, &mut count);
                emit(&num[..n]);
                count += n as i32;
                if fl.left {
                    pad(w.saturating_sub(total), b' ', emit, &mut count);
                }
            }
            b'u' | b'o' | b'x' | b'X' => {
                let v: u64 = match len {
                    1 => ap.gp() as u8 as u64,
                    2 => ap.gp() as u16 as u64,
                    0 => ap.gp() as u32 as u64,
                    _ => ap.gp(),
                };
                let base = match spec {
                    b'o' => 8,
                    b'x' | b'X' => 16,
                    _ => 10,
                };
                let mut num = [0u8; 64];
                let mut n = emit_uint(v, base, spec == b'X', &mut num);
                if prec == 0 && v == 0 {
                    n = 0;
                }
                let prefix: &[u8] = if fl.alt && v != 0 {
                    match spec {
                        b'x' => b"0x",
                        b'X' => b"0X",
                        b'o' => b"0",
                        _ => b"",
                    }
                } else {
                    b""
                };
                let zeros = if prec > n as i32 { (prec - n as i32) as usize } else { 0 };
                let total = n + zeros + prefix.len();
                let w = if width > total as i32 { width as usize } else { 0 };
                if !fl.left && !fl.zero {
                    pad(w.saturating_sub(total), b' ', emit, &mut count);
                }
                emit(prefix);
                count += prefix.len() as i32;
                if !fl.left && fl.zero {
                    pad(w.saturating_sub(total), b'0', emit, &mut count);
                } else {
                    pad(zeros, b'0', emit, &mut count);
                }
                emit(&num[..n]);
                count += n as i32;
                if fl.left {
                    pad(w.saturating_sub(total), b' ', emit, &mut count);
                }
            }
            b'c' => {
                let ch = ap.gp() as u8;
                let w = if width > 1 { width as usize } else { 0 };
                if !fl.left {
                    pad(w.saturating_sub(1), b' ', emit, &mut count);
                }
                emit(&[ch]);
                count += 1;
                if fl.left {
                    pad(w.saturating_sub(1), b' ', emit, &mut count);
                }
            }
            b's' => {
                let mut p = ap.ptr();
                if p.is_null() {
                    p = b"(null)\0".as_ptr() as *mut u8;
                }
                let mut n = strlen(p);
                if prec >= 0 && n > prec as usize {
                    n = prec as usize;
                }
                let w = if width > n as i32 { width as usize } else { 0 };
                if !fl.left {
                    pad(w.saturating_sub(n), b' ', emit, &mut count);
                }
                if n > 0 {
                    emit(core::slice::from_raw_parts(p, n));
                    count += n as i32;
                }
                if fl.left {
                    pad(w.saturating_sub(n), b' ', emit, &mut count);
                }
            }
            b'p' => {
                let v = ap.gp();
                let mut num = [0u8; 64];
                let n = emit_uint(v, 16, false, &mut num);
                let mut tmp = [0u8; 66];
                tmp[0] = b'0';
                tmp[1] = b'x';
                for j in 0..n {
                    tmp[2 + j] = num[j];
                }
                let total = n + 2;
                let w = if width > total as i32 { width as usize } else { 0 };
                if !fl.left {
                    pad(w.saturating_sub(total), b' ', emit, &mut count);
                }
                emit(&tmp[..total]);
                count += total as i32;
                if fl.left {
                    pad(w.saturating_sub(total), b' ', emit, &mut count);
                }
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' | b'a' | b'A' => {
                let v = ap.fp();
                let mut tmp = [0u8; 512];
                let p = if prec < 0 { 6 } else { prec as usize };
                let mut out = 0usize;
                // Rust core fmt into a fixed buffer adapter.
                struct Buf<'a> {
                    b: &'a mut [u8; 512],
                    n: usize,
                }
                impl<'a> core::fmt::Write for Buf<'a> {
                    fn write_str(&mut self, s: &str) -> core::fmt::Result {
                        let bs = s.as_bytes();
                        let take = if self.n + bs.len() > self.b.len() { self.b.len() - self.n } else { bs.len() };
                        self.b[self.n..self.n + take].copy_from_slice(&bs[..take]);
                        self.n += take;
                        Ok(())
                    }
                }
                let neg = v.is_sign_negative() && !v.is_nan();
                let absv = if neg { -v } else { v };
                let mut b = Buf { b: &mut tmp, n: 0 };
                use core::fmt::Write;
                if v.is_nan() {
                    let _ = write!(b, "{}", if spec.is_ascii_uppercase() { "NAN" } else { "nan" });
                } else if v.is_infinite() {
                    let _ = write!(b, "{}", if spec.is_ascii_uppercase() { "INF" } else { "inf" });
                } else {
                    match spec {
                        b'f' | b'F' => {
                            let _ = write!(b, "{:.*}", p, absv);
                        }
                        b'e' | b'E' => {
                            let _ = write!(b, "{:.*e}", p, absv);
                            if spec == b'E' {
                                for k in 0..b.n {
                                    if b.b[k] == b'e' {
                                        b.b[k] = b'E';
                                    }
                                }
                            }
                        }
                        b'g' | b'G' => {
                            let p0 = if p == 0 { 1 } else { p };
                            let exp = if absv == 0.0 {
                                0
                            } else {
                                let l = crate::math::log10(absv);
                                crate::math::floor(l) as i32
                            };
                            if exp < -4 || exp >= p0 as i32 {
                                let _ = write!(b, "{:.*e}", p0 - 1, absv);
                                strip_g(&mut b.b[..b.n], true, spec == b'G');
                                b.n = crate::string::strlen(b.b.as_ptr());
                            } else {
                                let frac = (p0 as i32 - 1 - exp).max(0) as usize;
                                let _ = write!(b, "{:.*}", frac, absv);
                                strip_g(&mut b.b[..b.n], false, false);
                                b.n = crate::string::strlen(b.b.as_ptr());
                            }
                        }
                        _ => {
                            // %a: hexadecimal float, implemented as hex of the bits' mantissa
                            let bits = absv.to_bits();
                            let exp_bits = ((bits >> 52) & 0x7ff) as i32;
                            let frac = bits & ((1u64 << 52) - 1);
                            if exp_bits == 0 && frac == 0 {
                                let _ = write!(b, "0x0p+0");
                            } else {
                                let e = if exp_bits == 0 { -1022 } else { exp_bits - 1023 };
                                let lead = if exp_bits == 0 { 0 } else { 1 };
                                let _ = write!(b, "0x{}", lead);
                                if frac != 0 {
                                    let mut f = frac;
                                    let mut hex = [0u8; 13];
                                    let mut h = 0;
                                    while f != 0 && h < 13 {
                                        hex[h] = b"0123456789abcdef"[((f >> 48) & 0xf) as usize];
                                        f = (f << 4) & ((1u64 << 52) - 1);
                                        h += 1;
                                    }
                                    let _ = write!(b, ".");
                                    for k in 0..h {
                                        b.b[b.n] = if spec == b'A' { (hex[k] as char).to_ascii_uppercase() as u8 } else { hex[k] };
                                        b.n += 1;
                                    }
                                }
                                let _ = write!(b, "p{}{}", if e >= 0 { "+" } else { "" }, e);
                            }
                        }
                    }
                }
                out = b.n;
                if neg {
                    // prefix sign
                    let total = out + 1;
                    let sign = b'-';
                    let w = if width > total as i32 { width as usize } else { 0 };
                    let zeros = if fl.zero && !fl.left && prec < 0 { w.saturating_sub(total) } else { 0 };
                    if !fl.left && !fl.zero {
                        pad(w.saturating_sub(total), b' ', emit, &mut count);
                    }
                    emit(&[sign]);
                    count += 1;
                    pad(zeros, b'0', emit, &mut count);
                    emit(&tmp[..out]);
                    count += out as i32;
                    if fl.left {
                        pad(w.saturating_sub(total), b' ', emit, &mut count);
                    }
                } else {
                    let total = out + if fl.plus || fl.space { 1 } else { 0 };
                    let w = if width > total as i32 { width as usize } else { 0 };
                    let zeros = if fl.zero && !fl.left && prec < 0 { w.saturating_sub(total) } else { 0 };
                    if !fl.left && !fl.zero {
                        pad(w.saturating_sub(total), b' ', emit, &mut count);
                    }
                    if fl.plus {
                        emit(b"+");
                        count += 1;
                    } else if fl.space {
                        emit(b" ");
                        count += 1;
                    }
                    pad(zeros, b'0', emit, &mut count);
                    emit(&tmp[..out]);
                    count += out as i32;
                    if fl.left {
                        pad(w.saturating_sub(total), b' ', emit, &mut count);
                    }
                }
                let _ = &mut buf;
            }
            b'n' => {
                let p = ap.ptr() as *mut i32;
                if !p.is_null() {
                    *p = count;
                }
            }
            _ => {
                emit(&[b'%', spec]);
                count += 2;
            }
        }
    }
    count
}

fn strip_g(buf: &mut [u8], sci: bool, upper: bool) {
    // strip trailing zeros in the fractional part
    let n = unsafe { strlen(buf.as_ptr()) };
    if sci {
        let mut epos = n;
        for i in 0..n {
            if buf[i] == b'e' || buf[i] == b'E' {
                epos = i;
                break;
            }
        }
        let mut end = epos;
        if end > 0 {
            let mut dot = end;
            for i in 0..end {
                if buf[i] == b'.' {
                    dot = i;
                    break;
                }
            }
            if dot < end {
                while end > dot + 1 && buf[end - 1] == b'0' {
                    end -= 1;
                }
                if end == dot + 1 {
                    end = dot;
                }
            }
        }
        if end < n {
            let tail_len = n - epos;
            for i in 0..tail_len {
                buf[end + i] = buf[epos + i];
            }
            buf[end + tail_len] = 0;
        }
        if upper {
            for i in 0..end + (n - epos) {
                if buf[i] == b'e' {
                    buf[i] = b'E';
                }
            }
        }
    } else {
        let mut dot = n;
        for i in 0..n {
            if buf[i] == b'.' {
                dot = i;
                break;
            }
        }
        if dot < n {
            let mut end = n;
            while end > dot + 1 && buf[end - 1] == b'0' {
                end -= 1;
            }
            if end == dot + 1 {
                end = dot;
            }
            buf[end] = 0;
        }
    }
}

struct SliceSink<'a> {
    buf: *mut u8,
    cap: usize,
    len: usize,
    _m: core::marker::PhantomData<&'a ()>,
}
impl<'a> SliceSink<'a> {
    unsafe fn emit(&mut self, data: &[u8]) {
        if self.cap > 0 && self.len < self.cap - 1 {
            let room = self.cap - 1 - self.len;
            let take = if data.len() > room { room } else { data.len() };
            memcpy(self.buf.add(self.len), data.as_ptr(), take);
            self.len += take;
        } else {
            self.len += data.len();
        }
    }
}

unsafe fn vsnprintf_impl(buf: *mut u8, size: usize, fmt: *const u8, ap: *mut VaList) -> i32 {
    let mut sink = SliceSink {
        buf,
        cap: size,
        len: 0,
        _m: core::marker::PhantomData,
    };
    let mut f = |d: &[u8]| sink.emit(d);
    let r = vformat(fmt, ap, &mut f);
    if size > 0 && !buf.is_null() {
        let end = if sink.len < size { sink.len } else { size - 1 };
        *buf.add(end) = 0;
    }
    r
}

#[no_mangle]
pub unsafe extern "C" fn vsnprintf(buf: *mut u8, size: usize, fmt: *const u8, ap: *mut VaList) -> i32 {
    vsnprintf_impl(buf, size, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn vsprintf(buf: *mut u8, fmt: *const u8, ap: *mut VaList) -> i32 {
    vsnprintf_impl(buf, usize::MAX, fmt, ap)
}
extern "C" {
    pub fn vfprintf(file: *mut FILE, fmt: *const u8, ap: *mut VaList) -> i32;
}
#[no_mangle]
pub unsafe extern "C" fn __air_printf(fmt: *const u8, ap: *mut VaList) -> i32 {
    vfprintf(stdout, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_fprintf(file: *mut FILE, fmt: *const u8, ap: *mut VaList) -> i32 {
    vfprintf(file, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_sprintf(buf: *mut u8, fmt: *const u8, ap: *mut VaList) -> i32 {
    vsnprintf_impl(buf, usize::MAX, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_snprintf(buf: *mut u8, size: usize, fmt: *const u8, ap: *mut VaList) -> i32 {
    vsnprintf_impl(buf, size, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_dprintf(fd: i32, fmt: *const u8, ap: *mut VaList) -> i32 {
    vfprintf_fd(fd, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_asprintf(strp: *mut *mut u8, fmt: *const u8, ap: *mut VaList) -> i32 {
    vasprintf(strp, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn vasprintf(strp: *mut *mut u8, fmt: *const u8, ap: *mut VaList) -> i32 {
    let n = vsnprintf_impl(core::ptr::null_mut(), 0, fmt, ap);
    if n < 0 {
        *strp = core::ptr::null_mut();
        return -1;
    }
    let p = crate::malloc::malloc(n as usize + 1);
    if p.is_null() {
        *strp = core::ptr::null_mut();
        return -1;
    }
    // Re-run formatting with a fresh copy of the va_list state.
    let saved = VaList {
        gp_offset: (*ap).gp_offset,
        fp_offset: (*ap).fp_offset,
        overflow_arg_area: (*ap).overflow_arg_area,
        reg_save_area: (*ap).reg_save_area,
    };
    vsnprintf_impl(p, n as usize + 1, fmt, ap);
    *ap = saved;
    *strp = p;
    n
}

// ---- sscanf ----------------------------------------------------------------

unsafe fn is_space(c: u8) -> bool {
    c == b' ' || (c >= 9 && c <= 13)
}

#[no_mangle]
pub unsafe extern "C" fn vsscanf(s: *const u8, fmt: *const u8, ap: *mut VaList) -> i32 {
    let ap = &mut *ap;
    let mut si = 0usize;
    let mut fi = 0usize;
    let mut matched = 0i32;
    while *fmt.add(fi) != 0 {
        if is_space(*fmt.add(fi)) {
            while is_space(*fmt.add(fi)) {
                fi += 1;
            }
            while is_space(*s.add(si)) {
                si += 1;
            }
            continue;
        }
        if *fmt.add(fi) != b'%' {
            if *s.add(si) != *fmt.add(fi) {
                break;
            }
            si += 1;
            fi += 1;
            continue;
        }
        fi += 1;
        if *fmt.add(fi) == b'%' {
            if *s.add(si) != b'%' {
                break;
            }
            si += 1;
            fi += 1;
            continue;
        }
        let mut suppress = false;
        if *fmt.add(fi) == b'*' {
            suppress = true;
            fi += 1;
        }
        let mut width = 0usize;
        while *fmt.add(fi) >= b'0' && *fmt.add(fi) <= b'9' {
            width = width * 10 + (*fmt.add(fi) - b'0') as usize;
            fi += 1;
        }
        let mut lng = 0;
        loop {
            match *fmt.add(fi) {
                b'h' => {
                    lng = 1;
                    fi += 1;
                }
                b'l' => {
                    lng = 2;
                    fi += 1;
                }
                b'z' | b't' | b'j' => {
                    lng = 2;
                    fi += 1;
                }
                _ => break,
            }
        }
        let spec = *fmt.add(fi);
        fi += 1;
        if spec == b'n' {
            if !suppress {
                let p = ap.ptr() as *mut i32;
                if !p.is_null() {
                    *p = si as i32;
                }
            }
            continue;
        }
        if spec == b'c' {
            let n = if width == 0 { 1 } else { width };
            if *s.add(si) == 0 {
                break;
            }
            if !suppress {
                let p = ap.ptr();
                for k in 0..n {
                    let c = *s.add(si + k);
                    if c == 0 {
                        break;
                    }
                    *p.add(k) = c;
                }
            }
            si += n;
            if !suppress {
                matched += 1;
            }
            continue;
        }
        while is_space(*s.add(si)) {
            si += 1;
        }
        match spec {
            b's' => {
                if *s.add(si) == 0 {
                    break;
                }
                let start = si;
                let mut n = 0;
                while *s.add(si) != 0 && !is_space(*s.add(si)) && (width == 0 || n < width) {
                    si += 1;
                    n += 1;
                }
                if !suppress {
                    let p = ap.ptr();
                    for k in 0..n {
                        *p.add(k) = *s.add(start + k);
                    }
                    *p.add(n) = 0;
                    matched += 1;
                }
            }
            b'd' | b'i' | b'u' | b'x' | b'X' | b'o' => {
                let mut base = match spec {
                    b'x' | b'X' => 16,
                    b'o' => 8,
                    b'i' => 0,
                    _ => 10,
                };
                let mut p = s.add(si);
                if *p == b'-' || *p == b'+' {
                    p = p.add(1);
                }
                if base == 0 {
                    if *p == b'0' && (*p.add(1) == b'x' || *p.add(1) == b'X') {
                        base = 16;
                    } else if *p == b'0' {
                        base = 8;
                    } else {
                        base = 10;
                    }
                } else if base == 16 && *p == b'0' && (*p.add(1) == b'x' || *p.add(1) == b'X') {
                    p = p.add(1);
                }
                let start = si;
                let (val, end) = parse_int(p, base);
                if end == p {
                    break;
                }
                si = end as usize - s as usize;
                let _ = start;
                if !suppress {
                    match lng {
                        0 => {
                            let ptr = ap.ptr() as *mut i32;
                            *ptr = val as i32;
                        }
                        1 => {
                            let ptr = ap.ptr() as *mut i16;
                            *ptr = val as i16;
                        }
                        _ => {
                            let ptr = ap.ptr() as *mut i64;
                            *ptr = val;
                        }
                    }
                    matched += 1;
                }
            }
            b'f' | b'F' | b'e' | b'E' | b'g' | b'G' => {
                let mut endp: *const u8 = core::ptr::null();
                let val = crate::stdlib::strtod(s.add(si), &mut endp);
                if endp == s.add(si) {
                    break;
                }
                si = endp as usize - s as usize;
                if !suppress {
                    if lng == 2 {
                        let ptr = ap.ptr() as *mut f64;
                        *ptr = val;
                    } else {
                        let ptr = ap.ptr() as *mut f32;
                        *ptr = val as f32;
                    }
                    matched += 1;
                }
            }
            _ => break,
        }
    }
    matched
}

unsafe fn parse_int(s: *const u8, base: i32) -> (i64, *const u8) {
    let mut p = s;
    if *p == b'-' || *p == b'+' {
        p = p.add(1);
    }
    while *p != 0 {
        let c = *p;
        let d = if c >= b'0' && c <= b'9' {
            (c - b'0') as i32
        } else if c >= b'a' && c <= b'z' {
            (c - b'a' + 10) as i32
        } else if c >= b'A' && c <= b'Z' {
            (c - b'A' + 10) as i32
        } else {
            99
        };
        if d >= base {
            break;
        }
        p = p.add(1);
    }
    let mut endp: *const u8 = core::ptr::null();
    let mut tmp = [0u8; 128];
    let n = p as usize - s as usize;
    let take = if n >= tmp.len() { tmp.len() - 1 } else { n };
    memcpy(tmp.as_mut_ptr(), s, take);
    tmp[take] = 0;
    let v = crate::stdlib::strtol(tmp.as_ptr(), &mut endp, base);
    (v, p)
}

#[no_mangle]
pub unsafe extern "C" fn __air_sscanf(s: *const u8, fmt: *const u8, ap: *mut VaList) -> i32 {
    vsscanf(s, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_fscanf(file: *mut FILE, fmt: *const u8, ap: *mut VaList) -> i32 {
    // read up to 4095 bytes from file and run sscanf on it
    let mut buf = [0u8; 4096];
    let mut n = 0usize;
    while n + 1 < buf.len() {
        let c = crate::stdio::fgetc(file);
        if c < 0 {
            break;
        }
        buf[n] = c as u8;
        n += 1;
    }
    buf[n] = 0;
    vsscanf(buf.as_ptr(), fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn __air_scanf(fmt: *const u8, ap: *mut VaList) -> i32 {
    __air_fscanf(crate::stdio::stdin, fmt, ap)
}
