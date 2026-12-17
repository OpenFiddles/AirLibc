//! Character classification and conversion (C locale).

#[no_mangle]
pub extern "C" fn isalpha(c: i32) -> i32 {
    let c = c & 0xff;
    ((c >= 'a' as i32 && c <= 'z' as i32) || (c >= 'A' as i32 && c <= 'Z' as i32)) as i32
}
#[no_mangle]
pub extern "C" fn isdigit(c: i32) -> i32 {
    (c >= '0' as i32 && c <= '9' as i32) as i32
}
#[no_mangle]
pub extern "C" fn isalnum(c: i32) -> i32 {
    (isalpha(c) != 0 || isdigit(c) != 0) as i32
}
#[no_mangle]
pub extern "C" fn isspace(c: i32) -> i32 {
    (c == 32 || (c >= 9 && c <= 13)) as i32
}
#[no_mangle]
pub extern "C" fn isblank(c: i32) -> i32 {
    (c == 32 || c == 9) as i32
}
#[no_mangle]
pub extern "C" fn isupper(c: i32) -> i32 {
    (c >= 'A' as i32 && c <= 'Z' as i32) as i32
}
#[no_mangle]
pub extern "C" fn islower(c: i32) -> i32 {
    (c >= 'a' as i32 && c <= 'z' as i32) as i32
}
#[no_mangle]
pub extern "C" fn isxdigit(c: i32) -> i32 {
    (isdigit(c) != 0
        || (c >= 'a' as i32 && c <= 'f' as i32)
        || (c >= 'A' as i32 && c <= 'F' as i32)) as i32
}
#[no_mangle]
pub extern "C" fn ispunct(c: i32) -> i32 {
    ((c >= 33 && c <= 47) || (c >= 58 && c <= 64) || (c >= 91 && c <= 96) || (c >= 123 && c <= 126)) as i32
}
#[no_mangle]
pub extern "C" fn isprint(c: i32) -> i32 {
    (c >= 32 && c <= 126) as i32
}
#[no_mangle]
pub extern "C" fn isgraph(c: i32) -> i32 {
    (c >= 33 && c <= 126) as i32
}
#[no_mangle]
pub extern "C" fn iscntrl(c: i32) -> i32 {
    ((c >= 0 && c < 32) || c == 127) as i32
}
#[no_mangle]
pub extern "C" fn isascii(c: i32) -> i32 {
    (c >= 0 && c <= 127) as i32
}
#[no_mangle]
pub extern "C" fn tolower(c: i32) -> i32 {
    if isupper(c) != 0 {
        c + 32
    } else {
        c
    }
}
#[no_mangle]
pub extern "C" fn toupper(c: i32) -> i32 {
    if islower(c) != 0 {
        c - 32
    } else {
        c
    }
}
#[no_mangle]
pub extern "C" fn toascii(c: i32) -> i32 {
    c & 0x7f
}

// glibc-style tables some code asks for directly.
static CTYPE_B: [u16; 384] = make_b();
static CTYPE_TOLOWER: [i32; 384] = make_lower();
static CTYPE_TOUPPER: [i32; 384] = make_upper();
static mut CTYPE_B_PTR: *const u16 = core::ptr::null();
static mut CTYPE_LOWER_PTR: *const i32 = core::ptr::null();
static mut CTYPE_UPPER_PTR: *const i32 = core::ptr::null();

const fn make_b() -> [u16; 384] {
    let mut t = [0u16; 384];
    let mut i = 0;
    while i < 384 {
        let c = i as i32 - 128;
        let mut v = 0u16;
        if c >= 'a' as i32 && c <= 'z' as i32 {
            v |= 0x100 | 0x200;
        }
        if c >= 'A' as i32 && c <= 'Z' as i32 {
            v |= 0x100 | 0x400;
        }
        if c >= '0' as i32 && c <= '9' as i32 {
            v |= 0x400 | 0x800;
        }
        if c == 32 || (c >= 9 && c <= 13) {
            v |= 0x2000;
        }
        if c >= 33 && c <= 126 {
            v |= 0x4000;
        }
        if c == 32 || c == 9 {
            v |= 0x1;
        }
        if (c >= 0 && c < 32) || c == 127 {
            v |= 0x2;
        }
        if c >= 33 && c <= 47 || c >= 58 && c <= 64 || c >= 91 && c <= 96 || c >= 123 && c <= 126 {
            v |= 0x4;
        }
        if (c >= 'a' as i32 && c <= 'z' as i32) || (c >= 'A' as i32 && c <= 'Z' as i32) {
            v |= 0x8;
        }
        if c >= '0' as i32 && c <= '9' as i32 || c >= 'a' as i32 && c <= 'f' as i32 || c >= 'A' as i32 && c <= 'F' as i32 {
            v |= 0x1000;
        }
        if c < 0 {
            v = 0;
        }
        t[i] = v;
        i += 1;
    }
    t
}
const fn make_lower() -> [i32; 384] {
    let mut t = [0i32; 384];
    let mut i = 0;
    while i < 384 {
        let c = i as i32 - 128;
        t[i] = if c >= 'A' as i32 && c <= 'Z' as i32 { c + 32 } else { c };
        i += 1;
    }
    t
}
const fn make_upper() -> [i32; 384] {
    let mut t = [0i32; 384];
    let mut i = 0;
    while i < 384 {
        let c = i as i32 - 128;
        t[i] = if c >= 'a' as i32 && c <= 'z' as i32 { c - 32 } else { c };
        i += 1;
    }
    t
}
#[no_mangle]
pub unsafe extern "C" fn __ctype_b_loc() -> *mut *const u16 {
    CTYPE_B_PTR = CTYPE_B.as_ptr().add(128);
    &raw mut CTYPE_B_PTR
}
#[no_mangle]
pub unsafe extern "C" fn __ctype_tolower_loc() -> *mut *const i32 {
    CTYPE_LOWER_PTR = CTYPE_TOLOWER.as_ptr().add(128);
    &raw mut CTYPE_LOWER_PTR
}
#[no_mangle]
pub unsafe extern "C" fn __ctype_toupper_loc() -> *mut *const i32 {
    CTYPE_UPPER_PTR = CTYPE_TOUPPER.as_ptr().add(128);
    &raw mut CTYPE_UPPER_PTR
}
