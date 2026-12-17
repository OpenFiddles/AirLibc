//! Schild: builds crt1.o and lays out out/libairlibc.a + out/include.
//!
//! Usage: cargo run --release --bin airlibc-build

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("out");
    fs::create_dir_all(out.join("include")).expect("create out/include");

    // 1. Build the static library
    let cargo_bin = std::env::var("CARGO").unwrap_or_else(|_| {
        let h = std::env::var("HOME").unwrap_or_default();
        let p = format!("{h}/.cargo/bin/cargo");
        if Path::new(&p).exists() { p } else { "cargo".to_string() }
    });
    let status = Command::new(&cargo_bin)
        .args(["build", "--release", "--lib"])
        .current_dir(&root)
        .status()
        .expect("run cargo build --lib");
    if !status.success() {
        eprintln!("airlibc-build: cargo build --lib failed");
        std::process::exit(1);
    }
    let lib = root.join("target/release/libairlibc.a");
    fs::copy(&lib, out.join("libairlibc.a")).expect("copy libairlibc.a");

    // 2. Build crt1.o from src/crt.rs with rustc
    let rustc = std::env::var("RUSTC").unwrap_or_else(|_| {
        let h = std::env::var("HOME").unwrap_or_default();
        let p = format!("{h}/.cargo/bin/rustc");
        if Path::new(&p).exists() { p } else { "rustc".to_string() }
    });
    let status = Command::new(&rustc)
        .args([
            "--edition=2021",
            "--crate-type=lib",
            "--emit=obj",
            "-O",
            "-C",
            "panic=abort",
            "-C",
            "opt-level=2",
            "src/crt.rs",
            "-o",
        ])
        .arg(out.join("crt1.o"))
        .current_dir(&root)
        .status()
        .expect("run rustc for crt1.o");
    if !status.success() {
        eprintln!("airlibc-build: rustc crt1.o failed");
        std::process::exit(1);
    }

    // 3. Copy the headers
    copy_dir(&root.join("include"), &out.join("include"));
    println!("airlibc-build: wrote {} (crt1.o, libairlibc.a, include/)", out.display());
}

fn copy_dir(src: &Path, dst: &Path) {
    fs::create_dir_all(dst).expect("create dir");
    for entry in fs::read_dir(src).expect("read dir") {
        let entry = entry.expect("entry");
        let p = entry.path();
        if p.is_dir() {
            copy_dir(&p, &dst.join(entry.file_name()));
        } else {
            fs::copy(&p, dst.join(entry.file_name())).expect("copy header");
        }
    }
}
