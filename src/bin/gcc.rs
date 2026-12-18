//! airlibc-gcc: toolchain wrapper that links programs against AirLibc.
//!
//!   airlibc-gcc [--dynamic|--static] [gcc options/files]
//!
//! Default (--dynamic): links against libairlibc.so with crt1_dyn.o and
//!   interpreter /lib/ld-airlibc.so.
//! --static: links the classic static way against libairlibc.a + crt1.o.
//! -c / -shared: compile or build a shared object with the AirLibc headers.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn out_dir() -> PathBuf {
    if let Ok(p) = env::var("AIRLIBC_OUT") {
        return PathBuf::from(p);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("out")
}

fn main() {
    let out = out_dir();
    let mut mode = "dynamic";
    let mut user: Vec<String> = Vec::new();
    for a in env::args().skip(1) {
        match a.as_str() {
            "--dynamic" => mode = "dynamic",
            "--static" => mode = "static",
            _ => user.push(a),
        }
    }
    let compile_only = user.iter().any(|a| a == "-c" || a == "-E" || a == "-S");
    let shared = user.iter().any(|a| a == "-shared");

    let libgcc = Command::new("gcc")
        .arg("-print-libgcc-file-name")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default();

    let mut cmd = Command::new("gcc");
    cmd.arg("-nostdlib")
        .arg("-fno-stack-protector")
        .arg("-fno-builtin")
        .arg("-I")
        .arg(out.join("include"));
    if compile_only {
        cmd.args(&user);
        return finish(cmd);
    }
    if shared {
        cmd.arg("-fPIC")
            .args(&user)
            .arg("-L")
            .arg(&out)
            .arg("-Wl,-rpath,/usr/lib/airlibc");
        if !user.iter().any(|a| a == "-nostdlib") {
            cmd.arg("-lairlibc");
        }
        return finish(cmd);
    }
    if mode == "static" {
        cmd.arg("-static").arg("-no-pie").args(&user);
        cmd.arg(out.join("crt1.o"))
            .arg(out.join("libairlibc.a"));
        if !libgcc.is_empty() {
            cmd.arg(libgcc);
        }
        return finish(cmd);
    }
    // dynamic executable
    let ld_so = env::var("AIRLIBC_LD_SO").unwrap_or_else(|_| "/lib/ld-airlibc.so".to_string());
    let rpath = env::var("AIRLIBC_RPATH").unwrap_or_else(|_| "/usr/lib/airlibc".to_string());
    cmd.arg("-fPIE").arg("-pie").args(&user);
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
    finish(cmd)
}

fn finish(mut cmd: Command) {
    let status = cmd.status().expect("spawn gcc");
    std::process::exit(status.code().unwrap_or(1));
}
