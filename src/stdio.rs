//! stdio: FILE streams, buffering, and the non-printf line/file functions.

use crate::errno::*;
use crate::malloc::{free, malloc};
use crate::printf::{VaList, vformat};
use crate::string::{memcpy, strlen, strncmp};
use crate::sys;

pub const F_RD: i32 = 1;
pub const F_WR: i32 = 2;
pub const F_LINE: i32 = 4;
pub const F_UNBUF: i32 = 8;
pub const F_EOF: i32 = 16;
pub const F_ERR: i32 = 32;
pub const F_APPEND: i32 = 64;
pub const F_OWN: i32 = 128;
pub const F_DYNAMIC: i32 = 256;

#[repr(C)]
pub struct FILE {
    pub fd: i32,
    pub flags: i32,
    pub rbuf: *mut u8,
    pub rcap: usize,
    pub rpos: usize,
    pub rlen: usize,
    pub wbuf: *mut u8,
    pub wcap: usize,
    pub wlen: usize,
    pub unget: i32,
}

impl FILE {
    pub const fn new(fd: i32, flags: i32) -> FILE {
        FILE {
            fd,
            flags,
            rbuf: core::ptr::null_mut(),
            rcap: 0,
            rpos: 0,
            rlen: 0,
            wbuf: core::ptr::null_mut(),
            wcap: 0,
            wlen: 0,
            unget: -1,
        }
    }
}

static mut STDIN_BUF: [u8; 1024] = [0; 1024];
static mut STDOUT_BUF: [u8; 1024] = [0; 1024];
static mut STDIN_FILE: FILE = FILE::new(0, F_RD);
static mut STDOUT_FILE: FILE = FILE::new(1, F_WR | F_LINE);
static mut STDERR_FILE: FILE = FILE::new(2, F_WR | F_UNBUF);

#[no_mangle]
pub static mut stdin: *mut FILE = &raw mut STDIN_FILE;
#[no_mangle]
pub static mut stdout: *mut FILE = &raw mut STDOUT_FILE;
#[no_mangle]
pub static mut stderr: *mut FILE = &raw mut STDERR_FILE;

pub unsafe fn __air_stdio_init() {
    STDIN_FILE = FILE::new(0, F_RD);
    STDIN_FILE.rbuf = core::ptr::addr_of_mut!(STDIN_BUF) as *mut u8;
    STDIN_FILE.rcap = 1024;
    STDOUT_FILE = FILE::new(1, F_WR | F_LINE);
    STDOUT_FILE.wbuf = core::ptr::addr_of_mut!(STDOUT_BUF) as *mut u8;
    STDOUT_FILE.wcap = 1024;
    STDERR_FILE = FILE::new(2, F_WR | F_UNBUF);
    STDERR_FILE.wbuf = core::ptr::null_mut();
    STDERR_FILE.wcap = 0;
    stdin = &raw mut STDIN_FILE;
    stdout = &raw mut STDOUT_FILE;
    stderr = &raw mut STDERR_FILE;
}

unsafe fn flush_write(f: *mut FILE) {
    if !f.is_null() && (*f).wlen > 0 {
        let mut off = 0usize;
        while off < (*f).wlen {
            let r = sys::write((*f).fd, (*f).wbuf.add(off), (*f).wlen - off);
            if r <= 0 {
                if r < 0 && get_errno() == EINTR {
                    continue;
                }
                (*f).flags |= F_ERR;
                break;
            }
            off += r as usize;
        }
        (*f).wlen = 0;
    }
}

pub unsafe fn __air_stdio_flush_all() {
    flush_write(&raw mut STDOUT_FILE);
    flush_write(&raw mut STDERR_FILE);
}

pub unsafe fn __air_flush_file(f: *mut FILE) {
    if !f.is_null() {
        flush_write(f);
    }
}

unsafe fn write_bytes(f: *mut FILE, data: *const u8, len: usize) -> usize {
    if f.is_null() || (*f).flags & F_WR == 0 {
        if !f.is_null() {
            (*f).flags |= F_ERR;
        }
        return 0;
    }
    if len == 0 {
        return 0;
    }
    if (*f).flags & F_UNBUF != 0 {
        let mut off = 0usize;
        while off < len {
            let r = sys::write((*f).fd, data.add(off), len - off);
            if r <= 0 {
                if r < 0 && get_errno() == EINTR {
                    continue;
                }
                (*f).flags |= F_ERR;
                return off;
            }
            off += r as usize;
        }
        return len;
    }
    // Buffered: copy into the write buffer, flushing as needed.
    let mut off = 0usize;
    while off < len {
        if (*f).wlen == (*f).wcap {
            flush_write(f);
        }
        let room = (*f).wcap - (*f).wlen;
        let take = if len - off < room { len - off } else { room };
        if (*f).wbuf.is_null() || take == 0 {
            // No buffer: direct write.
            let mut w = 0usize;
            while w < len - off {
                let r = sys::write((*f).fd, data.add(off + w), len - off - w);
                if r <= 0 {
                    (*f).flags |= F_ERR;
                    return off + w;
                }
                w += r as usize;
            }
            return len;
        }
        memcpy((*f).wbuf.add((*f).wlen), data.add(off), take);
        (*f).wlen += take;
        off += take;
        if (*f).flags & F_LINE != 0 {
            let mut j = 0usize;
            let mut nl = false;
            while j < take {
                if *data.add(off - take + j) == b'\n' {
                    nl = true;
                    break;
                }
                j += 1;
            }
            if nl {
                flush_write(f);
            }
        }
    }
    len
}

unsafe fn fill_read(f: *mut FILE) -> bool {
    if f.is_null() || (*f).flags & F_RD == 0 {
        return false;
    }
    if (*f).rbuf.is_null() || (*f).rcap == 0 {
        (*f).flags |= F_ERR;
        return false;
    }
    (*f).rpos = 0;
    (*f).rlen = 0;
    loop {
        let r = sys::read((*f).fd, (*f).rbuf, (*f).rcap);
        if r < 0 {
            if get_errno() == EINTR {
                continue;
            }
            (*f).flags |= F_ERR;
            return false;
        }
        if r == 0 {
            (*f).flags |= F_EOF;
            return false;
        }
        (*f).rlen = r as usize;
        return true;
    }
}

#[no_mangle]
pub unsafe extern "C" fn fputc(c: i32, f: *mut FILE) -> i32 {
    let b = c as u8;
    if write_bytes(f, &b, 1) == 1 {
        b as i32
    } else {
        -1
    }
}
#[no_mangle]
pub unsafe extern "C" fn putc(c: i32, f: *mut FILE) -> i32 {
    fputc(c, f)
}
#[no_mangle]
pub unsafe extern "C" fn putchar(c: i32) -> i32 {
    fputc(c, stdout)
}
#[no_mangle]
pub unsafe extern "C" fn fputs(s: *const u8, f: *mut FILE) -> i32 {
    let n = strlen(s);
    if write_bytes(f, s, n) == n {
        0
    } else {
        -1
    }
}
#[no_mangle]
pub unsafe extern "C" fn puts(s: *const u8) -> i32 {
    let n = strlen(s);
    let mut r = write_bytes(stdout, s, n);
    let nl = b'\n';
    r += write_bytes(stdout, &nl, 1);
    if r as usize == n + 1 {
        0
    } else {
        -1
    }
}
#[no_mangle]
pub unsafe extern "C" fn fgetc(f: *mut FILE) -> i32 {
    if f.is_null() || (*f).flags & F_RD == 0 {
        return -1;
    }
    if (*f).unget >= 0 {
        let c = (*f).unget;
        (*f).unget = -1;
        return c;
    }
    if (*f).rpos >= (*f).rlen {
        if !fill_read(f) {
            return -1;
        }
    }
    let c = *(*f).rbuf.add((*f).rpos);
    (*f).rpos += 1;
    c as i32
}
#[no_mangle]
pub unsafe extern "C" fn getc(f: *mut FILE) -> i32 {
    fgetc(f)
}
#[no_mangle]
pub unsafe extern "C" fn getchar() -> i32 {
    fgetc(stdin)
}
#[no_mangle]
pub unsafe extern "C" fn ungetc(c: i32, f: *mut FILE) -> i32 {
    if f.is_null() || c < 0 {
        return -1;
    }
    (*f).unget = c as u8 as i32;
    (*f).flags &= !F_EOF;
    c
}
#[no_mangle]
pub unsafe extern "C" fn fgets(buf: *mut u8, n: i32, f: *mut FILE) -> *mut u8 {
    if n <= 0 || f.is_null() {
        return core::ptr::null_mut();
    }
    let mut i = 0usize;
    let limit = n as usize - 1;
    while i < limit {
        let c = fgetc(f);
        if c < 0 {
            if i == 0 {
                return core::ptr::null_mut();
            }
            break;
        }
        *buf.add(i) = c as u8;
        i += 1;
        if c == b'\n' as i32 {
            break;
        }
    }
    *buf.add(i) = 0;
    buf
}
#[no_mangle]
pub unsafe extern "C" fn fread(ptr: *mut u8, size: usize, nmemb: usize, f: *mut FILE) -> usize {
    let total = size.saturating_mul(nmemb);
    let mut got = 0usize;
    while got < total {
        let c = fgetc(f);
        if c < 0 {
            break;
        }
        *ptr.add(got) = c as u8;
        got += 1;
    }
    if size == 0 {
        0
    } else {
        got / size
    }
}
#[no_mangle]
pub unsafe extern "C" fn fwrite(ptr: *const u8, size: usize, nmemb: usize, f: *mut FILE) -> usize {
    let total = size.saturating_mul(nmemb);
    let w = write_bytes(f, ptr, total);
    if size == 0 {
        0
    } else {
        w / size
    }
}
#[no_mangle]
pub unsafe extern "C" fn fflush(f: *mut FILE) -> i32 {
    if f.is_null() {
        flush_write(&raw mut STDOUT_FILE);
        flush_write(&raw mut STDERR_FILE);
        return 0;
    }
    flush_write(f);
    if (*f).flags & F_ERR != 0 {
        -1
    } else {
        0
    }
}
#[no_mangle]
pub unsafe extern "C" fn feof(f: *mut FILE) -> i32 {
    if f.is_null() { 1 } else { ((*f).flags & F_EOF != 0) as i32 }
}
#[no_mangle]
pub unsafe extern "C" fn ferror(f: *mut FILE) -> i32 {
    if f.is_null() { 1 } else { ((*f).flags & F_ERR != 0) as i32 }
}
#[no_mangle]
pub unsafe extern "C" fn clearerr(f: *mut FILE) {
    if !f.is_null() {
        (*f).flags &= !(F_EOF | F_ERR);
    }
}
#[no_mangle]
pub unsafe extern "C" fn fileno(f: *mut FILE) -> i32 {
    if f.is_null() { -1 } else { (*f).fd }
}
#[no_mangle]
pub unsafe extern "C" fn fdopen(fd: i32, mode: *const u8) -> *mut FILE {
    let (flags, _) = parse_mode(mode);
    if flags == 0 {
        set_errno(EINVAL);
        return core::ptr::null_mut();
    }
    let f = malloc(core::mem::size_of::<FILE>()) as *mut FILE;
    if f.is_null() {
        return core::ptr::null_mut();
    }
    (*f) = FILE::new(fd, flags);
    alloc_buffers(f);
    f
}
unsafe fn alloc_buffers(f: *mut FILE) {
    let buf = malloc(4096);
    if !buf.is_null() {
        if (*f).flags & F_RD != 0 {
            (*f).rbuf = buf;
            (*f).rcap = 4096;
        } else {
            (*f).wbuf = buf;
            (*f).wcap = 4096;
        }
    }
}
unsafe fn parse_mode(mode: *const u8) -> (i32, i32) {
    if mode.is_null() {
        return (0, 0);
    }
    let c = *mode;
    let mut flags = match c {
        b'r' => F_RD,
        b'w' => F_WR,
        b'a' => F_WR | F_APPEND,
        _ => 0,
    };
    if flags == 0 {
        return (0, 0);
    }
    let mut plus = false;
    let mut i = 1usize;
    while *mode.add(i) != 0 {
        match *mode.add(i) {
            b'+' => plus = true,
            b'e' => flags |= 0,
            b'x' | b'b' | b't' => {}
            _ => {}
        }
        i += 1;
    }
    if plus {
        flags |= F_RD | F_WR;
    }
    (flags, c as i32)
}
#[no_mangle]
pub unsafe extern "C" fn fopen(path: *const u8, mode: *const u8) -> *mut FILE {
    let (flags, kind) = parse_mode(mode);
    if flags == 0 {
        set_errno(EINVAL);
        return core::ptr::null_mut();
    }
    let mut oflags = match kind as u8 {
        b'r' => sys::O_RDONLY,
        b'w' => sys::O_WRONLY | sys::O_CREAT | sys::O_TRUNC,
        b'a' => sys::O_WRONLY | sys::O_CREAT | sys::O_APPEND,
        _ => sys::O_RDONLY,
    };
    if flags & F_RD != 0 && flags & F_WR != 0 {
        oflags = sys::O_RDWR | (oflags & (sys::O_CREAT | sys::O_TRUNC | sys::O_APPEND));
    }
    let fd = sys::open(path, oflags, 0o666);
    if fd < 0 {
        return core::ptr::null_mut();
    }
    let f = malloc(core::mem::size_of::<FILE>()) as *mut FILE;
    if f.is_null() {
        sys::close(fd);
        return core::ptr::null_mut();
    }
    (*f) = FILE::new(fd, flags | F_OWN);
    alloc_buffers(f);
    f
}
#[no_mangle]
pub unsafe extern "C" fn freopen(path: *const u8, mode: *const u8, f: *mut FILE) -> *mut FILE {
    if f.is_null() {
        return core::ptr::null_mut();
    }
    flush_write(f);
    if (*f).flags & F_OWN != 0 && (*f).fd > 2 {
        sys::close((*f).fd);
    }
    let (flags, kind) = parse_mode(mode);
    if flags == 0 {
        return core::ptr::null_mut();
    }
    let mut oflags = match kind as u8 {
        b'r' => sys::O_RDONLY,
        b'w' => sys::O_WRONLY | sys::O_CREAT | sys::O_TRUNC,
        b'a' => sys::O_WRONLY | sys::O_CREAT | sys::O_APPEND,
        _ => sys::O_RDONLY,
    };
    if flags & F_RD != 0 && flags & F_WR != 0 {
        oflags = sys::O_RDWR | (oflags & (sys::O_CREAT | sys::O_TRUNC | sys::O_APPEND));
    }
    let fd = sys::open(path, oflags, 0o666);
    if fd < 0 {
        return core::ptr::null_mut();
    }
    let keep_rbuf = (*f).rbuf;
    let keep_rcap = (*f).rcap;
    let keep_wbuf = (*f).wbuf;
    let keep_wcap = (*f).wcap;
    let dynf = (*f).flags & F_DYNAMIC;
    (*f) = FILE::new(fd, flags | F_OWN | dynf);
    if flags & F_RD != 0 {
        (*f).rbuf = keep_rbuf;
        (*f).rcap = keep_rcap;
    } else {
        (*f).wbuf = keep_wbuf;
        (*f).wcap = keep_wcap;
    }
    f
}
#[no_mangle]
pub unsafe extern "C" fn fclose(f: *mut FILE) -> i32 {
    if f.is_null() {
        return -1;
    }
    let r = if (*f).flags & F_WR != 0 {
        fflush(f)
    } else {
        0
    };
    if (*f).flags & F_OWN != 0 && (*f).fd > 2 {
        sys::close((*f).fd);
    }
    if (*f).flags & F_DYNAMIC != 0 {
        if !(*f).rbuf.is_null() {
            free((*f).rbuf);
        }
        if !(*f).wbuf.is_null() {
            free((*f).wbuf);
        }
        free(f as *mut u8);
    }
    r
}
#[no_mangle]
pub unsafe extern "C" fn fseek(f: *mut FILE, off: i64, whence: i32) -> i32 {
    if f.is_null() {
        return -1;
    }
    flush_write(f);
    (*f).rpos = 0;
    (*f).rlen = 0;
    (*f).unget = -1;
    (*f).flags &= !F_EOF;
    if sys::lseek((*f).fd, off, whence) < 0 {
        return -1;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn ftell(f: *mut FILE) -> i64 {
    if f.is_null() {
        return -1;
    }
    let pos = sys::lseek((*f).fd, 0, sys::SEEK_CUR);
    if pos < 0 {
        return -1;
    }
    let r_back = ((*f).rlen - (*f).rpos) as i64;
    let w_ahead = (*f).wlen as i64;
    pos - r_back + w_ahead
}
#[no_mangle]
pub unsafe extern "C" fn rewind(f: *mut FILE) {
    let _ = fseek(f, 0, sys::SEEK_SET);
    if !f.is_null() {
        (*f).flags &= !F_ERR;
    }
}
#[no_mangle]
pub unsafe extern "C" fn fseeko(f: *mut FILE, off: i64, whence: i32) -> i32 {
    fseek(f, off, whence)
}
#[no_mangle]
pub unsafe extern "C" fn ftello(f: *mut FILE) -> i64 {
    ftell(f)
}
#[no_mangle]
pub unsafe extern "C" fn setvbuf(f: *mut FILE, buf: *mut u8, mode: i32, size: usize) -> i32 {
    if f.is_null() {
        return -1;
    }
    flush_write(f);
    let b = if buf.is_null() && size > 0 { malloc(size) } else { buf };
    let sz = if size == 0 { 1024 } else { size };
    if (*f).flags & F_RD != 0 {
        (*f).rbuf = b;
        (*f).rcap = sz;
    } else {
        (*f).wbuf = b;
        (*f).wcap = sz;
    }
    (*f).flags &= !(F_LINE | F_UNBUF);
    match mode {
        1 => (*f).flags |= F_LINE,   // _IOLBF
        2 => (*f).flags |= F_UNBUF,  // _IONBF
        _ => {}                        // _IOFBF
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn setbuf(f: *mut FILE, buf: *mut u8) {
    let _ = setvbuf(f, buf, if buf.is_null() { 2 } else { 0 }, if buf.is_null() { 0 } else { 4096 });
}
#[no_mangle]
pub unsafe extern "C" fn getline(lineptr: *mut *mut u8, n: *mut usize, f: *mut FILE) -> isize {
    getdelim(lineptr, n, b'\n' as i32, f)
}
#[no_mangle]
pub unsafe extern "C" fn getdelim(lineptr: *mut *mut u8, n: *mut usize, delim: i32, f: *mut FILE) -> isize {
    if lineptr.is_null() || n.is_null() || f.is_null() {
        return -1;
    }
    if (*lineptr).is_null() || *n == 0 {
        *n = 128;
        *lineptr = malloc(*n);
        if (*lineptr).is_null() {
            return -1;
        }
    }
    let mut len = 0usize;
    loop {
        let c = fgetc(f);
        if c < 0 {
            if len == 0 {
                return -1;
            }
            break;
        }
        if len + 1 >= *n {
            let newn = *n * 2;
            let p = crate::malloc::realloc(*lineptr, newn);
            if p.is_null() {
                return -1;
            }
            *lineptr = p;
            *n = newn;
        }
        *(*lineptr).add(len) = c as u8;
        len += 1;
        if c == delim {
            break;
        }
    }
    *(*lineptr).add(len) = 0;
    len as isize
}
#[no_mangle]
pub unsafe extern "C" fn vfprintf(file: *mut FILE, fmt: *const u8, ap: *mut VaList) -> i32 {
    let mut total = 0i32;
    let mut sink = |d: &[u8]| {
        let w = write_bytes(file, d.as_ptr(), d.len());
        total += w as i32;
    };
    let r = vformat(fmt, ap, &mut sink);
    if (r as usize) != total as usize {
        return -1;
    }
    r
}
#[no_mangle]
pub unsafe extern "C" fn vfprintf_fd(fd: i32, fmt: *const u8, ap: *mut VaList) -> i32 {
    let f = malloc(core::mem::size_of::<FILE>()) as *mut FILE;
    if f.is_null() {
        return -1;
    }
    (*f) = FILE::new(fd, F_WR | F_UNBUF);
    let r = vfprintf(f, fmt, ap);
    free(f as *mut u8);
    r
}
#[no_mangle]
pub unsafe extern "C" fn vdprintf(fd: i32, fmt: *const u8, ap: *mut VaList) -> i32 {
    vfprintf_fd(fd, fmt, ap)
}
#[no_mangle]
pub unsafe extern "C" fn fgetpos(f: *mut FILE, pos: *mut i64) -> i32 {
    let p = ftell(f);
    if p < 0 {
        return -1;
    }
    *pos = p;
    0
}
#[no_mangle]
pub unsafe extern "C" fn fsetpos(f: *mut FILE, pos: *const i64) -> i32 {
    fseek(f, *pos, sys::SEEK_SET)
}
#[no_mangle]
pub unsafe extern "C" fn remove(path: *const u8) -> i32 {
    if sys::unlink(path) == 0 {
        0
    } else {
        sys::rmdir(path)
    }
}
#[no_mangle]
pub unsafe extern "C" fn rename_std(old: *const u8, new: *const u8) -> i32 {
    sys::rename(old, new)
}
#[no_mangle]
pub unsafe extern "C" fn tmpfile() -> *mut FILE {
    let mut tmpl = *b"/tmp/flariumXXXXXX\0";
    let fd = crate::stdlib::mkstemp(tmpl.as_mut_ptr());
    if fd < 0 {
        return core::ptr::null_mut();
    }
    sys::unlink(tmpl.as_ptr());
    let f = malloc(core::mem::size_of::<FILE>()) as *mut FILE;
    if f.is_null() {
        sys::close(fd);
        return core::ptr::null_mut();
    }
    (*f) = FILE::new(fd, F_RD | F_WR | F_OWN);
    alloc_buffers(f);
    f
}
#[no_mangle]
pub unsafe extern "C" fn funopen_placeholder() -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn flockfile(f: *mut FILE) {
    let _ = f;
}
#[no_mangle]
pub unsafe extern "C" fn funlockfile(f: *mut FILE) {
    let _ = f;
}
#[no_mangle]
pub unsafe extern "C" fn getc_unlocked(f: *mut FILE) -> i32 {
    fgetc(f)
}
#[no_mangle]
pub unsafe extern "C" fn putc_unlocked(c: i32, f: *mut FILE) -> i32 {
    fputc(c, f)
}
#[no_mangle]
pub unsafe extern "C" fn fread_unlocked(p: *mut u8, s: usize, n: usize, f: *mut FILE) -> usize {
    fread(p, s, n, f)
}
#[no_mangle]
pub unsafe extern "C" fn fwrite_unlocked(p: *const u8, s: usize, n: usize, f: *mut FILE) -> usize {
    fwrite(p, s, n, f)
}
#[no_mangle]
pub unsafe extern "C" fn __freading(f: *mut FILE) -> i32 {
    if f.is_null() { 0 } else { ((*f).flags & F_RD != 0) as i32 }
}
#[no_mangle]
pub unsafe extern "C" fn __fwriting(f: *mut FILE) -> i32 {
    if f.is_null() { 0 } else { ((*f).flags & F_WR != 0) as i32 }
}
#[no_mangle]
pub unsafe extern "C" fn __fpending(f: *mut FILE) -> usize {
    if f.is_null() { 0 } else { (*f).wlen }
}
#[no_mangle]
pub unsafe extern "C" fn __fsetlocking(_f: *mut FILE, _t: i32) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn __air_open_memstream_unused() -> i32 {
    0
}
