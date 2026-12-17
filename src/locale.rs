//! locale.h: C/POSIX locale basics.

#[no_mangle]
pub extern "C" fn setlocale(_category: i32, locale: *const u8) -> *const u8 {
    // Only the C/POSIX locale is built in; "" and "C" both select it.
    let _ = locale;
    b"C\0".as_ptr()
}
#[repr(C)]
pub struct Lconv {
    decimal_point: *const u8,
    thousands_sep: *const u8,
    grouping: *const u8,
    int_curr_symbol: *const u8,
    currency_symbol: *const u8,
    mon_decimal_point: *const u8,
    mon_thousands_sep: *const u8,
    mon_grouping: *const u8,
    positive_sign: *const u8,
    negative_sign: *const u8,
    int_frac_digits: i8,
    frac_digits: i8,
    p_cs_precedes: i8,
    p_sep_by_space: i8,
    n_cs_precedes: i8,
    n_sep_by_space: i8,
    p_sign_posn: i8,
    n_sign_posn: i8,
    int_p_cs_precedes: i8,
    int_p_sep_by_space: i8,
    int_n_cs_precedes: i8,
    int_n_sep_by_space: i8,
    int_p_sign_posn: i8,
    int_n_sign_posn: i8,
}
struct LconvWrap(Lconv);
unsafe impl Sync for LconvWrap {}
static CONV: LconvWrap = LconvWrap(Lconv {
    decimal_point: b".\0".as_ptr(),
    thousands_sep: b"\0".as_ptr(),
    grouping: b"\0".as_ptr(),
    int_curr_symbol: b"\0".as_ptr(),
    currency_symbol: b"\0".as_ptr(),
    mon_decimal_point: b"\0".as_ptr(),
    mon_thousands_sep: b"\0".as_ptr(),
    mon_grouping: b"\0".as_ptr(),
    positive_sign: b"\0".as_ptr(),
    negative_sign: b"\0".as_ptr(),
    int_frac_digits: 127,
    frac_digits: 127,
    p_cs_precedes: 127,
    p_sep_by_space: 127,
    n_cs_precedes: 127,
    n_sep_by_space: 127,
    p_sign_posn: 127,
    n_sign_posn: 127,
    int_p_cs_precedes: 127,
    int_p_sep_by_space: 127,
    int_n_cs_precedes: 127,
    int_n_sep_by_space: 127,
    int_p_sign_posn: 127,
    int_n_sign_posn: 127,
});
#[no_mangle]
pub extern "C" fn localeconv() -> *const Lconv {
    &CONV.0
}
pub const LC_ALL: i32 = 6;
pub const LC_COLLATE: i32 = 3;
pub const LC_CTYPE: i32 = 0;
pub const LC_MONETARY: i32 = 4;
pub const LC_NUMERIC: i32 = 1;
pub const LC_TIME: i32 = 2;
pub const LC_MESSAGES: i32 = 5;

#[no_mangle]
pub unsafe extern "C" fn mblen(_s: *const u8, _n: usize) -> i32 {
    1
}
#[no_mangle]
pub unsafe extern "C" fn mbtowc(wc: *mut u32, s: *const u8, n: usize) -> i32 {
    if s.is_null() {
        return 0;
    }
    if n == 0 {
        return 0;
    }
    let c = *s;
    if c < 0x80 {
        if !wc.is_null() {
            *wc = c as u32;
        }
        1
    } else {
        // Basic 2-byte UTF-8 decode
        if n >= 2 && (c & 0xe0) == 0xc0 {
            let c2 = *s.add(1);
            if !wc.is_null() {
                *wc = (((c & 0x1f) as u32) << 6) | (c2 & 0x3f) as u32;
            }
            2
        } else {
            if !wc.is_null() {
                *wc = c as u32;
            }
            1
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn wctomb(s: *mut u8, wc: u32) -> i32 {
    if s.is_null() {
        return 0;
    }
    if wc < 0x80 {
        *s = wc as u8;
        1
    } else if wc < 0x800 {
        *s = (0xc0 | (wc >> 6)) as u8;
        *s.add(1) = (0x80 | (wc & 0x3f)) as u8;
        2
    } else {
        *s = (0xe0 | (wc >> 12)) as u8;
        *s.add(1) = (0x80 | ((wc >> 6) & 0x3f)) as u8;
        *s.add(2) = (0x80 | (wc & 0x3f)) as u8;
        3
    }
}
#[no_mangle]
pub unsafe extern "C" fn mbstowcs(dst: *mut u32, src: *const u8, n: usize) -> usize {
    let mut i = 0usize;
    let mut o = 0usize;
    while *src.add(i) != 0 && o < n {
        let mut wc = 0u32;
        let l = mbtowc(&mut wc, src.add(i), 4);
        if l <= 0 {
            break;
        }
        *dst.add(o) = wc;
        o += 1;
        i += l as usize;
    }
    o
}
#[no_mangle]
pub unsafe extern "C" fn wcstombs(dst: *mut u8, src: *const u32, n: usize) -> usize {
    let mut i = 0usize;
    let mut o = 0usize;
    while *src.add(i) != 0 && o + 4 < n {
        let l = wctomb(dst.add(o), *src.add(i));
        if l <= 0 {
            break;
        }
        o += l as usize;
        i += 1;
    }
    if n > 0 {
        *dst.add(o) = 0;
    }
    o
}
#[no_mangle]
pub extern "C" fn towlower(c: u32) -> u32 {
    if c >= 'A' as u32 && c <= 'Z' as u32 {
        c + 32
    } else {
        c
    }
}
#[no_mangle]
pub extern "C" fn towupper(c: u32) -> u32 {
    if c >= 'a' as u32 && c <= 'z' as u32 {
        c - 32
    } else {
        c
    }
}
#[no_mangle]
pub extern "C" fn iswspace(c: u32) -> i32 {
    (c == 32 || (c >= 9 && c <= 13)) as i32
}
#[no_mangle]
pub extern "C" fn iswalpha(c: u32) -> i32 {
    ((c >= 'a' as u32 && c <= 'z' as u32) || (c >= 'A' as u32 && c <= 'Z' as u32)) as i32
}
#[no_mangle]
pub extern "C" fn iswdigit(c: u32) -> i32 {
    (c >= '0' as u32 && c <= '9' as u32) as i32
}
#[no_mangle]
pub extern "C" fn wcwidth(c: u32) -> i32 {
    if c == 0 {
        0
    } else if c < 32 || (c >= 0x7f && c < 0xa0) {
        -1
    } else {
        1
    }
}
#[no_mangle]
pub unsafe extern "C" fn nl_langinfo(_item: i32) -> *const u8 {
    b"UTF-8\0".as_ptr()
}
