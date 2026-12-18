//! ld-airlibc.so: the AirLibc ELF64 dynamic linker (x86_64 Linux).
//!
//! Pure Rust (`#![no_std]`), self-contained. The kernel starts it as the
//! PT_INTERP of a dynamically linked program. It self-relocates in a small
//! assembly bootstrap, then maps DT_NEEDED shared libraries, resolves symbols
//! (including versioned symbols), applies RELA/RELR/TLS/IRELATIVE relocations,
//! sets up static TLS and the thread pointer, runs constructors, calls the
//! program entry point, runs destructors on exit, and exports
//! dlopen/dlsym/dlclose/dlerror and __tls_get_addr to libairlibc.so.

#![no_std]
#![no_main]
#![allow(non_camel_case_types)]
#![allow(static_mut_refs)]

use core::arch::{asm, global_asm};
use core::panic::PanicInfo;

// ---------------------------------------------------------------------------
// Assembly bootstrap: locate our own load bias (AT_BASE), apply our own
// relative/GLOB_DAT/JUMP_SLOT/RELR relocations, then call ld_main(sp).
// ---------------------------------------------------------------------------

// The loader is split into included parts to keep each file reviewable.
include!("ld_part1.rs");
include!("ld_part2.rs");
include!("ld_part3.rs");
include!("ld_part4.rs");
include!("ld_part5.rs");
include!("ld_part6.rs");
