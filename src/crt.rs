//! crt1.o for x86_64 Linux: the process entry point.
//!
//! `_start` reads argc/argv/envp from the initial stack and calls
//! `__airlibc_enter(main, argc, argv, envp)` in Rust. Link with `-no-pie`.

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
    lea rdi, [rip + main]         /* main */
    call __airlibc_enter
    hlt
    .size _start, .-_start

    .section .note.GNU-stack,"",@progbits
"#
);
