//! crt1_dyn.o for x86_64 Linux: entry point for dynamically linked programs.
//!
//! The dynamic linker (`ld-airlibc.so`) has already mapped shared libraries,
//! applied relocations, set up TLS and run constructors. This `_start` only
//! forwards argc/argv/envp and `main` to `__airlibc_enter_dyn` in
//! `libairlibc.so`.

#![no_std]

core::arch::global_asm!(
    r#"
    .section .text
    .globl _start
    .type _start, @function
_start:
    xor ebp, ebp
    mov rsi, [rsp]                /* argc */
    lea rdx, [rsp + 8]            /* argv */
    lea rcx, [rdx + rsi*8 + 8]    /* envp = argv + argc + 1 */
    and rsp, -16                  /* SysV: 16-byte aligned before call */
    lea rdi, [rip + main]         /* main (PIE-safe) */
    call __airlibc_enter_dyn
    hlt
    .size _start, .-_start

    .section .note.GNU-stack,"",@progbits
"#
);
