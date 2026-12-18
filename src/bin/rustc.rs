//! airlibc-rustc: Rust toolchain wrapper for programs that use AirLibc.
//!
//!   airlibc-rustc [rustc options/file ...]
//!
//! It invokes rustc with this binary as the linker. In linker mode it drops
//! glibc/musl-specific library flags from rustc's link line and links against
//! out/libairlibc.so with crt1_dyn.o and the ld-airlibc.so interpreter.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn out_dir() -> PathBuf {
    if let Ok(p) = env::var("AIRLIBC_OUT") {
        return PathBuf::from(p);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out")
}

fn linker_mode() -> ! {
    let out = out_dir();
    let ld_so = env::var("AIRLIBC_LD_SO").unwrap_or_else(|_| "/lib/ld-airlibc.so".to_string());
    let rpath = env::var("AIRLIBC_RPATH").unwrap_or_else(|_| "/usr/lib/airlibc".to_string());
    let mut args: Vec<String> = Vec::new();
    for a in env::args().skip(1) {
        match a.as_str() {
            "-lgcc_s" | "-lutil" | "-lrt" | "-lpthread" | "-lm" | "-ldl" | "-lc"
            | "-Wl,--gc-sections" => {}
            _ => args.push(a),
        }
    }
    let libgcc = Command::new("gcc").arg("-print-libgcc-file-name").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let libgcc_eh = Command::new("gcc").arg("-print-file-name=libgcc_eh.a").output().ok().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default();
    let mut cmd = Command::new("gcc");
    cmd.arg("-nostdlib").args(&args);
    cmd.arg(out.join("crt1_dyn.o"))
        .arg("-L")
        .arg(&out)
        .arg(format!("-Wl,--dynamic-linker={ld_so}"))
        .arg(format!("-Wl,-rpath,{rpath}"))
        .arg("-Wl,--no-as-needed")
        .arg("-lairlibc");
    if !libgcc.is_empty() {
        cmd.arg(libgcc);
    }
    if !libgcc_eh.is_empty() {
        cmd.arg(libgcc_eh);
    }
    let status = cmd.status().expect("spawn gcc");
    std::process::exit(status.code().unwrap_or(1));
}

fn main() {
    if env::var("AIRLIBC_RUST_LINKER").is_ok() {
        linker_mode();
    }
    let exe = env::current_exe().expect("current_exe");
    let mut cmd = Command::new("rustc");
    cmd.args(env::args().skip(1));
    cmd.arg("-C").arg(format!("linker={}", exe.display()));
    cmd.env("AIRLIBC_RUST_LINKER", "1");
    let status = cmd.status().expect("spawn rustc");
    std::process::exit(status.code().unwrap_or(1));
}
