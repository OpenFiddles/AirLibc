# AirLibc

AirLibc is the OpenFiddles C runtime and libc replacement for
[FlairiumOS](https://github.com/OpenFiddles/FlairiumOS). It is written in
pure Rust (`#![no_std]`) with x86_64 assembly entry points, and it replaces
musl/glibc in the FlairiumOS base system. No C source, no musl, no Alpine.

License: MIT.

- GitHub (source of truth): https://github.com/OpenFiddles/AirLibc
- GitLab mirror: https://gitlab.com/openfiddles/airlibc

## What is in the box

`libairlibc.a` plus `crt1.o` and a set of C headers provide:

- **Startup code (`crt1.o`)**: `_start` reads `argc`/`argv`/`envp`, runs
  `.init_array` constructors, calls `main`, runs `atexit` handlers and exits.
- **Linux x86_64 syscall layer**: files, stat, mmap, process, signals, time,
  futex, sockets, getrandom, mounts, uname, getdents64 and more.
- **Memory allocator**: mmap-backed malloc/free/calloc/realloc with size-class
  splitting/coalescing and a spin lock; memalign/aligned_alloc/posix_memalign.
- **String and memory functions**: asm `memcpy`/`memmove`/`memset`/`memcmp`/
  `memchr`/`strlen`, plus `str*` family, `strtok`, `strdup`, `strlcpy`,
  `strerror`/`strsignal`.
- **stdio**: `FILE`, `stdin`/`stdout`/`stderr`, fopen/fclose/fread/fwrite/
  fgets/fputs/puts/getline/tmpfile/fseek/ftell/fflush/setvbuf, plus the full
  printf family (`printf`, `fprintf`, `sprintf`, `snprintf`, `dprintf`,
  `asprintf`, `v*`, `%n`, flags, width, precision, `%f/%e/%g/%a`) and
  `sscanf`/`fscanf`/`scanf`.
- **stdlib**: `atoi`/`atol`/`strtol`/`strtoul`/`strtod`, `qsort`, `bsearch`,
  environment (`getenv`/`setenv`/`putenv`), `rand`, `system`, `mkstemp`,
  `realpath`, `getopt`/`getopt_long`, exit/abort.
- **math (libm)**: sqrt, floor/ceil/trunc/round/rint, exp/log/log2/log10,
  sin/cos/tan, asin/acos/atan/atan2, sinh/cosh/tanh, pow, cbrt, hypot, fmod,
  lgamma/tgamma, erf/erfc, frexp/ldexp/modf, float variants.
- **time**: `time`, `clock_gettime`/`gettimeofday`/`nanosleep`/`sleep`,
  `gmtime`/`localtime`/`mktime`/`timegm`, `strftime`, `asctime`/`ctime`.
- **locale basics**: C/POSIX locale, `setlocale`, `localeconv`, UTF-8 basics.
- **pthreads**: clone-based threads, mutex (normal/recursive), condition
  variables (timed wait), rwlock, once, barriers, thread-specific data.
- **dlopen/dlsym/dlclose/dlerror**: an in-process ELF64 dynamic loader that
  maps shared objects, applies x86_64 relocations, binds symbols against the
  main executable and loaded objects, and runs constructors.
- **sockets and DNS**: socket/bind/listen/accept/connect/send/recv/sendto/
  recvfrom/setsockopt/poll/select/socketpair, `inet_pton`/`inet_ntop`/
  `inet_aton`/`inet_ntoa`, `/etc/hosts`, UDP DNS resolver for A records,
  `getaddrinfo`/`freeaddrinfo`/`gethostbyname`.
- **POSIX extras**: dirent/opendir/readdir, pipe/dup/dup2, isatty, chroot,
  mount/umount, getuid/setgid family, fork/execve/execvp/waitpid, signals,
  `assert`.

Headers live in `include/`. They contain only ABI declarations; all
implementation code is Rust and x86_64 `global_asm!`.

## Build

```sh
cargo run --release --bin airlibc-build
```

This writes:

- `out/libairlibc.a` - the static runtime
- `out/libairlibc.so` - the same ABI as a shared library
- `out/crt1.o` - the static process entry point
- `out/crt1_dyn.o` - the dynamic process entry point
- `out/ld-airlibc.so` - the Rust ELF64 dynamic linker interpreter
- `out/include/` - the C headers
- `target/release/airlibc-gcc` - C toolchain wrapper (dynamic by default, `--static`)
- `target/release/airlibc-rustc` - Rust toolchain wrapper (links dynamically)

## Link a C program against AirLibc

Static (unchanged):

```sh
gcc -nostdlib -static -no-pie -fno-stack-protector -fno-builtin \
    -I out/include hello.c out/crt1.o out/libairlibc.a \
    "$(gcc -print-libgcc-file-name)" -o hello
```

Dynamic, with the AirLibc toolchain wrapper:

```sh
target/release/airlibc-gcc --dynamic -O2 hello.c -o hello
# or explicitly:
gcc -nostdlib -fPIE -pie -fno-stack-protector -fno-builtin -O2 \
    -I out/include hello.c out/crt1_dyn.o -L out -lairlibc \
    -Wl,--dynamic-linker=/lib/ld-airlibc.so -Wl,-rpath,/usr/lib/airlibc -o hello
```

Install `out/ld-airlibc.so` as `/lib/ld-airlibc.so` and `out/libairlibc.so`
as `/usr/lib/airlibc/libairlibc.so`. The interpreter handles `PT_INTERP`,
`PT_DYNAMIC`, `DT_NEEDED`, RELATIVE/GLOB_DAT/JUMP_SLOT/COPY/IRELATIVE/TLS
relocations, RELR, symbol versions (`DT_VERNEED`/`DT_VERDEF`), constructors and
destructors, static TLS and `__tls_get_addr`, and `dlopen`/`dlsym`/`dlclose`.
The dynamic linker is pure Rust (`src/ld.rs`) with a small assembly bootstrap
that self-relocates before calling into Rust.

Rust `std` programs can link dynamically with the Rust wrapper:

```sh
target/release/airlibc-rustc --edition=2021 -O -C panic=abort hello.rs -o hello
```

Headers are intentionally minimal and match the x86_64 Linux ABI that
AirLibc implements (not glibc extensions). C source compiled against AirLibc
must not use glibc-only features.

## Test

```sh
cargo run --release --bin airlibc-test
```

`cargo test` is not supported: AirLibc is `#![no_std]` and defines the C
runtime symbols itself (`open`, `malloc`, ...), which collide with the std
unit-test harness. The `airlibc-test` binary above is the real suite, and CI
(`.github/workflows/ci.yml`) runs it on every push to main.

The test runner writes real C programs to `target/airlibc-tests`, compiles
them with `gcc -nostdlib` against AirLibc only (no system libc), and runs them.
It currently proves:

- core: printf/snprintf formats, string/memory functions, ctype, strtol/strtod,
  qsort/bsearch, allocator stress, errno/strerror
- stdio: fopen/fseek/fread/fgets/getline/tmpfile/pipe/sscanf and argv
- math: 25+ libm functions checked against known values
- time/locale: gmtime/timegm/strftime/mktime, setlocale, stat, opendir, uname
- pthread: 4 threads with mutex counter, condvar wakeup, recursive mutex,
  once, TLS keys, rwlock readers/writer
- dlopen: builds a real shared object, loads it, resolves symbols, runs its
  ELF constructor, calls its functions
- net: socketpair, inet_pton/ntop (IPv4+IPv6), loopback TCP client/server with
  fork, `getaddrinfo("localhost")`, and a real UDP DNS query against a local
  DNS responder for `flarium.test` via `getaddrinfo` and `gethostbyname`
- third-party library: **cJSON v1.7.18** (real upstream C source) compiled and
  linked against AirLibc: parse, get, compare, print, and round-trip

## Known limits (honest list)

- Architecture: x86_64 Linux ABI only.
- ABI: targets the Linux kernel syscall ABI; it is not a glibc ABI clone.
  Programs that need glibc-only symbols or internal structures need porting.
- Dynamic linking: `/lib/ld-airlibc.so` is the `PT_INTERP` interpreter and
  `libairlibc.so` is the shared C runtime. The loader uses a static TLS area
  (1 MiB reserved) and keeps `dlclose`d pages mapped. Programs built for glibc
  or musl ABI internals that AirLibc does not implement still need porting.
- DNS: A records and `/etc/hosts` today; AAAA over DNS and search lists are
  not parsed yet. `gethostbyname`/`getaddrinfo` return IPv4 results.
- `dlclose` removes the module from the symbol scope but does not unmap pages.
- locale: C/POSIX only; no locale archive or multibyte locale tables.
- No C source is used anywhere in the repository.
