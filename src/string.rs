//! String and memory functions (C ABI).
//!
//! The hot primitives (memcpy, memmove, memset, memcmp, strlen) are written in
//! x86_64 assembly through `global_asm!` so Rust's optimizer can never turn
//! them into calls to themselves.

use crate::errno::*;
use crate::malloc::{free, malloc};

core::arch::global_asm!(
    r#"
    .section .text
    .globl memcpy
    .type memcpy, @function
memcpy:
    mov rax, rdi
    mov rcx, rdx
    rep movsb
    ret
    .size memcpy, .-memcpy

    .globl memmove
    .type memmove, @function
memmove:
    mov rax, rdi
    cmp rdi, rsi
    jbe .Lmm_fwd
    lea r8, [rsi + rdx]
    cmp rdi, r8
    jae .Lmm_fwd
    /* backward copy */
    mov rcx, rdx
    lea rdi, [rdi + rdx - 1]
    lea rsi, [rsi + rdx - 1]
    std
    rep movsb
    cld
    ret
.Lmm_fwd:
    mov rcx, rdx
    rep movsb
    ret
    .size memmove, .-memmove

    .globl memset
    .type memset, @function
memset:
    mov r8, rdi
    mov eax, esi
    mov rcx, rdx
    rep stosb
    mov rax, r8
    ret
    .size memset, .-memset

    .globl memcmp
    .type memcmp, @function
memcmp:
    xor eax, eax
    mov rcx, rdx
    test rcx, rcx
    jz .Lmc_done
    repe cmpsb
    je .Lmc_done
    movzx eax, byte ptr [rdi - 1]
    movzx ecx, byte ptr [rsi - 1]
    sub eax, ecx
.Lmc_done:
    ret
    .size memcmp, .-memcmp

    .globl strlen
    .type strlen, @function
strlen:
    mov rax, rdi
    xor ecx, ecx
    not rcx
    xor eax, eax
    repne scasb
    not rcx
    lea rax, [rcx - 1]
    ret
    .size strlen, .-strlen

    .globl memchr
    .type memchr, @function
memchr:
    mov rax, rdi
    mov rcx, rdx
    mov edx, esi
    test rcx, rcx
    jz .Lme_none
    mov rdi, rax
    mov al, dl
    repne scasb
    jne .Lme_none
    lea rax, [rdi - 1]
    ret
.Lme_none:
    xor eax, eax
    ret
    .size memchr, .-memchr

    .globl __memcpy_chk
    .type __memcpy_chk, @function
__memcpy_chk:
    /* (dest, src, len, destlen) */
    jmp memcpy
    .size __memcpy_chk, .-__memcpy_chk

    .section .note.GNU-stack,"",@progbits
"#
);

#[no_mangle]
pub unsafe extern "C" fn bzero(s: *mut u8, n: usize) {
    memset(s, 0, n);
}
#[no_mangle]
pub unsafe extern "C" fn bcmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    memcmp(a, b, n)
}
#[no_mangle]
pub unsafe extern "C" fn explicit_bzero(s: *mut u8, n: usize) {
    let mut i = 0;
    while i < n {
        core::ptr::write_volatile(s.add(i), 0);
        i += 1;
    }
}

extern "C" {
    pub fn memcpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
    pub fn memmove(dst: *mut u8, src: *const u8, n: usize) -> *mut u8;
    pub fn memset(dst: *mut u8, c: i32, n: usize) -> *mut u8;
    pub fn memcmp(a: *const u8, b: *const u8, n: usize) -> i32;
    pub fn memchr(s: *const u8, c: i32, n: usize) -> *const u8;
    pub fn strlen(s: *const u8) -> usize;
}

#[no_mangle]
pub unsafe extern "C" fn __bzero(s: *mut u8, n: usize) {
    memset(s, 0, n);
}

#[no_mangle]
pub unsafe extern "C" fn strnlen(s: *const u8, max: usize) -> usize {
    let mut i = 0;
    while i < max && *s.add(i) != 0 {
        i += 1;
    }
    i
}
#[no_mangle]
pub unsafe extern "C" fn strcpy(dst: *mut u8, src: *const u8) -> *mut u8 {
    let mut i = 0;
    loop {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            return dst;
        }
        i += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strncpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n {
        let c = *src.add(i);
        *dst.add(i) = c;
        if c == 0 {
            i += 1;
            while i < n {
                *dst.add(i) = 0;
                i += 1;
            }
            return dst;
        }
        i += 1;
    }
    dst
}
#[no_mangle]
pub unsafe extern "C" fn strcat(dst: *mut u8, src: *const u8) -> *mut u8 {
    let mut i = strlen(dst);
    let mut j = 0;
    loop {
        let c = *src.add(j);
        *dst.add(i) = c;
        if c == 0 {
            return dst;
        }
        i += 1;
        j += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strncat(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = strlen(dst);
    let mut j = 0;
    while j < n {
        let c = *src.add(j);
        *dst.add(i) = c;
        if c == 0 {
            return dst;
        }
        i += 1;
        j += 1;
    }
    *dst.add(i) = 0;
    dst
}
#[no_mangle]
pub unsafe extern "C" fn strcmp(a: *const u8, b: *const u8) -> i32 {
    let mut i = 0;
    loop {
        let x = *a.add(i);
        let y = *b.add(i);
        if x != y || x == 0 {
            return x as i32 - y as i32;
        }
        i += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strncmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let x = *a.add(i);
        let y = *b.add(i);
        if x != y || x == 0 {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn strcasecmp(a: *const u8, b: *const u8) -> i32 {
    let mut i = 0;
    loop {
        let x = lower(*a.add(i));
        let y = lower(*b.add(i));
        if x != y || x == 0 {
            return x as i32 - y as i32;
        }
        i += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strncasecmp(a: *const u8, b: *const u8, n: usize) -> i32 {
    let mut i = 0;
    while i < n {
        let x = lower(*a.add(i));
        let y = lower(*b.add(i));
        if x != y || x == 0 {
            return x as i32 - y as i32;
        }
        i += 1;
    }
    0
}
fn lower(c: u8) -> u8 {
    if c >= b'A' && c <= b'Z' {
        c + 32
    } else {
        c
    }
}
#[no_mangle]
pub unsafe extern "C" fn strchr(s: *const u8, c: i32) -> *const u8 {
    let ch = c as u8;
    let mut i = 0;
    loop {
        let x = *s.add(i);
        if x == ch {
            return s.add(i);
        }
        if x == 0 {
            return core::ptr::null();
        }
        i += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strchrnul(s: *const u8, c: i32) -> *const u8 {
    let ch = c as u8;
    let mut i = 0;
    loop {
        let x = *s.add(i);
        if x == ch || x == 0 {
            return s.add(i);
        }
        i += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strrchr(s: *const u8, c: i32) -> *const u8 {
    let ch = c as u8;
    let mut last: *const u8 = core::ptr::null();
    let mut i = 0;
    loop {
        let x = *s.add(i);
        if x == ch {
            last = s.add(i);
        }
        if x == 0 {
            return last;
        }
        i += 1;
    }
}
#[no_mangle]
pub unsafe extern "C" fn strstr(hay: *const u8, needle: *const u8) -> *const u8 {
    let nlen = strlen(needle);
    if nlen == 0 {
        return hay;
    }
    let mut i = 0;
    while *hay.add(i) != 0 {
        if strncmp(hay.add(i), needle, nlen) == 0 {
            return hay.add(i);
        }
        i += 1;
    }
    core::ptr::null()
}
#[no_mangle]
pub unsafe extern "C" fn memmem(hay: *const u8, hlen: usize, needle: *const u8, nlen: usize) -> *const u8 {
    if nlen == 0 {
        return hay;
    }
    if nlen > hlen {
        return core::ptr::null();
    }
    let mut i = 0;
    while i + nlen <= hlen {
        if memcmp(hay.add(i), needle, nlen) == 0 {
            return hay.add(i);
        }
        i += 1;
    }
    core::ptr::null()
}
#[no_mangle]
pub unsafe extern "C" fn strdup(s: *const u8) -> *mut u8 {
    let n = strlen(s);
    let p = malloc(n + 1);
    if p.is_null() {
        return core::ptr::null_mut();
    }
    memcpy(p, s, n + 1);
    p
}
#[no_mangle]
pub unsafe extern "C" fn strndup(s: *const u8, max: usize) -> *mut u8 {
    let n = strnlen(s, max);
    let p = malloc(n + 1);
    if p.is_null() {
        return core::ptr::null_mut();
    }
    memcpy(p, s, n);
    *p.add(n) = 0;
    p
}
#[no_mangle]
pub unsafe extern "C" fn strspn(s: *const u8, accept: *const u8) -> usize {
    let mut i = 0;
    while *s.add(i) != 0 {
        let mut j = 0;
        let mut found = false;
        while *accept.add(j) != 0 {
            if *accept.add(j) == *s.add(i) {
                found = true;
                break;
            }
            j += 1;
        }
        if !found {
            break;
        }
        i += 1;
    }
    i
}
#[no_mangle]
pub unsafe extern "C" fn strcspn(s: *const u8, reject: *const u8) -> usize {
    let mut i = 0;
    while *s.add(i) != 0 {
        let mut j = 0;
        while *reject.add(j) != 0 {
            if *reject.add(j) == *s.add(i) {
                return i;
            }
            j += 1;
        }
        i += 1;
    }
    i
}
#[no_mangle]
pub unsafe extern "C" fn strpbrk(s: *const u8, accept: *const u8) -> *const u8 {
    let i = strcspn(s, accept);
    if *s.add(i) != 0 {
        s.add(i)
    } else {
        core::ptr::null()
    }
}
static mut STRTOK_SAVE: *mut u8 = core::ptr::null_mut();
#[no_mangle]
pub unsafe extern "C" fn strtok(s: *mut u8, delim: *const u8) -> *mut u8 {
    strtok_r(s, delim, &mut STRTOK_SAVE)
}
#[no_mangle]
pub unsafe extern "C" fn strtok_r(s: *mut u8, delim: *const u8, save: *mut *mut u8) -> *mut u8 {
    let mut p = s;
    if p.is_null() {
        p = *save;
    }
    if p.is_null() {
        return core::ptr::null_mut();
    }
    while *p != 0 {
        let mut j = 0;
        let mut isd = false;
        while *delim.add(j) != 0 {
            if *delim.add(j) == *p {
                isd = true;
                break;
            }
            j += 1;
        }
        if !isd {
            break;
        }
        p = p.add(1);
    }
    if *p == 0 {
        *save = core::ptr::null_mut();
        return core::ptr::null_mut();
    }
    let start = p;
    while *p != 0 {
        let mut j = 0;
        let mut isd = false;
        while *delim.add(j) != 0 {
            if *delim.add(j) == *p {
                isd = true;
                break;
            }
            j += 1;
        }
        if isd {
            *p = 0;
            *save = p.add(1);
            return start;
        }
        p = p.add(1);
    }
    *save = core::ptr::null_mut();
    start
}
#[no_mangle]
pub unsafe extern "C" fn strsep(stringp: *mut *mut u8, delim: *const u8) -> *mut u8 {
    if stringp.is_null() || (*stringp).is_null() {
        return core::ptr::null_mut();
    }
    let p = *stringp;
    let end = strcspn(p, delim);
    if *p.add(end) != 0 {
        *p.add(end) = 0;
        *stringp = p.add(end + 1);
    } else {
        *stringp = core::ptr::null_mut();
    }
    p
}
#[no_mangle]
pub unsafe extern "C" fn strlcpy(dst: *mut u8, src: *const u8, sz: usize) -> usize {
    let n = strlen(src);
    if sz > 0 {
        let copy = if n < sz { n } else { sz - 1 };
        memcpy(dst, src, copy);
        *dst.add(copy) = 0;
    }
    n
}
#[no_mangle]
pub unsafe extern "C" fn strlcat(dst: *mut u8, src: *const u8, sz: usize) -> usize {
    let d = strnlen(dst, sz);
    let s = strlen(src);
    if d == sz {
        return sz + s;
    }
    let copy = if s < sz - d - 1 { s } else { sz - d - 1 };
    memcpy(dst.add(d), src, copy);
    *dst.add(d + copy) = 0;
    d + s
}
#[no_mangle]
pub unsafe extern "C" fn stpcpy(dst: *mut u8, src: *const u8) -> *mut u8 {
    let n = strlen(src);
    memcpy(dst, src, n + 1);
    dst.add(n)
}
#[no_mangle]
pub unsafe extern "C" fn stpncpy(dst: *mut u8, src: *const u8, n: usize) -> *mut u8 {
    let mut i = 0;
    while i < n && *src.add(i) != 0 {
        *dst.add(i) = *src.add(i);
        i += 1;
    }
    let end = dst.add(i);
    while i < n {
        *dst.add(i) = 0;
        i += 1;
    }
    end
}
#[no_mangle]
pub unsafe extern "C" fn strverscmp(a: *const u8, b: *const u8) -> i32 {
    strcmp(a, b)
}
#[no_mangle]
pub unsafe extern "C" fn strsignal(sig: i32) -> *const u8 {
    let s: &'static [u8] = match sig {
        1 => b"Hangup\0",
        2 => b"Interrupt\0",
        3 => b"Quit\0",
        6 => b"Aborted\0",
        9 => b"Killed\0",
        11 => b"Segmentation fault\0",
        13 => b"Broken pipe\0",
        14 => b"Alarm clock\0",
        15 => b"Terminated\0",
        17 => b"Child exited\0",
        19 => b"Stopped\0",
        _ => b"Unknown signal\0",
    };
    s.as_ptr()
}
#[no_mangle]
pub unsafe extern "C" fn strrawmemchr(s: *const u8, c: i32) -> *const u8 {
    strchrnul(s, c)
}
#[no_mangle]
pub unsafe extern "C" fn __strdup(s: *const u8) -> *mut u8 {
    let _ = get_errno();
    strdup(s)
}
