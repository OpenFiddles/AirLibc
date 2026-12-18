//! Builds the AirLibc outputs in out/:
//!   libairlibc.a, libairlibc.so, crt1.o, crt1_dyn.o, ld-airlibc.so,
//!   include/ and toolchain wrappers.
//!
//! Usage: cargo run --release --bin airlibc-build

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tool(name: &str, env: &str) -> String {
    if let Ok(v) = std::env::var(env) {
        return v;
    }
    let h = std::env::var("HOME").unwrap_or_default();
    let p = format!("{h}/.cargo/bin/{name}");
    if Path::new(&p).exists() { p } else { name.to_string() }
}

fn run_checked(cmd: &mut Command, what: &str) {
    let output = cmd.output().unwrap_or_else(|e| panic!("{what}: spawn: {e}"));
    if !output.status.success() {
        eprintln!("airlibc-build: {what} failed");
        eprintln!("{}", String::from_utf8_lossy(&output.stdout));
        eprintln!("{}", String::from_utf8_lossy(&output.stderr));
        std::process::exit(1);
    }
}

fn main() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let out = root.join("out");
    fs::create_dir_all(out.join("include")).expect("create out/include");

    let cargo_bin = tool("cargo", "CARGO");
    let rustc = tool("rustc", "RUSTC");

    // 1. Build the static library (PIC, so the same archive also links as .so)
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

    // Build the toolchain wrappers (airlibc-gcc, airlibc-rustc).
    let status = Command::new(&cargo_bin)
        .args(["build", "--release", "--bin", "airlibc-gcc", "--bin", "airlibc-rustc"])
        .current_dir(&root)
        .status()
        .expect("run cargo build wrappers");
    if !status.success() {
        eprintln!("airlibc-build: cargo build wrappers failed");
        std::process::exit(1);
    }

    // 2. Shared libairlibc.so with the same ABI as the static archive.
    //
    // The Rust static archive also contains compiler_builtins objects that define
    // weak hidden copies of libm/string symbols (fabs, sqrt, ...). GNU ld
    // localizes our exported definition when a hidden copy exists in the link,
    // so localize those duplicate compiler_builtins symbols first. Our public
    // AirLibc symbols are then the only global definitions and stay exported.
    let so_objs = out.join("so-obj");
    let _ = fs::remove_dir_all(&so_objs);
    fs::create_dir_all(&so_objs).expect("create so-obj");
    run_checked(
        Command::new("ar").arg("x").arg(&lib).current_dir(&so_objs),
        "extract libairlibc.a for .so",
    );
    let mut air_objs = Vec::new();
    let mut other_objs = Vec::new();
    for entry in fs::read_dir(&so_objs).expect("read so-obj") {
        let p = entry.expect("entry").path();
        if p.extension().and_then(|s| s.to_str()) != Some("o") {
            continue;
        }
        let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if name.starts_with("airlibc-") {
            air_objs.push(p);
        } else {
            other_objs.push(p);
        }
    }
    let defined_globals = |p: &Path| -> std::collections::HashSet<String> {
        let output = Command::new("nm").args(["-g", "--defined-only", "--format=posix"]).arg(p).output().expect("nm");
        let mut set = std::collections::HashSet::new();
        for line in String::from_utf8_lossy(&output.stdout).lines() {
            if let Some(sym) = line.split_whitespace().next() {
                set.insert(sym.to_string());
            }
        }
        set
    };
    let mut public = std::collections::HashSet::new();
    for p in &air_objs {
        public.extend(defined_globals(p));
    }
    let mut link_objs = air_objs;
    for p in other_objs {
        let dup: Vec<String> = defined_globals(&p).into_iter().filter(|s| public.contains(s)).collect();
        if dup.is_empty() {
            link_objs.push(p);
            continue;
        }
        let out_obj = p.with_extension("local.o");
        let mut cmd = Command::new("objcopy");
        for s in &dup {
            cmd.arg(format!("--localize-symbol={s}"));
        }
        cmd.arg(&p).arg(&out_obj);
        run_checked(&mut cmd, "localize duplicate symbols");
        link_objs.push(out_obj);
    }
    let mut ld_cmd = Command::new("gcc");
    ld_cmd
        .arg("-shared")
        .arg("-nostdlib")
        .arg("-Wl,-soname,libairlibc.so")
        .arg("-Wl,--hash-style=gnu")
        .arg("-Wl,--defsym=__init_array_start=0")
        .arg("-Wl,--defsym=__init_array_end=0");
    for p in &link_objs {
        ld_cmd.arg(p);
    }
    ld_cmd.arg("-o").arg(out.join("libairlibc.so"));
    run_checked(&mut ld_cmd, "link libairlibc.so");

    // 3. crt1.o (static) and crt1_dyn.o (dynamic)
    for (src, obj) in [("src/crt.rs", "crt1.o"), ("src/crt_dyn.rs", "crt1_dyn.o")] {
        run_checked(
            Command::new(&rustc)
                .args(["--edition=2021", "--crate-type=lib", "--emit=obj", "-O", "-C", "panic=abort", "-C", "opt-level=2"])
                .arg(src)
                .arg("-o")
                .arg(out.join(obj))
                .current_dir(&root),
            obj,
        );
    }

    // 4. ld-airlibc.so (the Rust dynamic linker interpreter)
    let map = out.join("ld-airlibc.map");
    fs::write(
        &map,
        "{\n  global:\n    _start;\n    __tls_get_addr;\n    __air_rtld_dlopen;\n    __air_rtld_dlsym;\n    __air_rtld_dlclose;\n    __air_rtld_dlerror;\n    __air_rtld_fini;\n  local: *;\n};\n",
    )
    .expect("write ld map");
    run_checked(
        Command::new(&rustc)
            .args([
                "--edition=2021",
                "--crate-type=bin",
                "--crate-name",
                "ld_airlibc",
                "-C",
                "panic=abort",
                "-C",
                "opt-level=2",
                "-C",
                "debuginfo=0",
                "-C",
                "relocation-model=pic",
                "-C",
                "link-arg=-nostdlib",
                "-C",
                "link-arg=-Wl,-e,_start",
                "-C",
                "link-arg=-Wl,-soname,ld-airlibc.so",
                "-C",
                "link-arg=-Wl,-Bsymbolic",
                "-C",
                "link-arg=-Wl,-z,noexecstack",
                "-C",
                "link-arg=-Wl,--hash-style=gnu",
                "-C",
                "link-arg=-Wl,--version-script",
                "-C",
                &format!("link-arg={}", map.display()),
                "src/ld.rs",
                "-o",
            ])
            .arg(out.join("ld-airlibc.so"))
            .current_dir(&root),
        "build ld-airlibc.so",
    );

    // 5. Copy the headers
    copy_dir(&root.join("include"), &out.join("include"));
    println!(
        "airlibc-build: wrote {} (crt1.o, crt1_dyn.o, libairlibc.a, libairlibc.so, ld-airlibc.so, include/)",
        out.display()
    );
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
