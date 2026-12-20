//! pthreads for AirLibc: clone threads, futex mutexes, condition variables,
//! read/write locks, once, barriers, thread-specific data.

use crate::errno::*;
use crate::malloc::{calloc, free, malloc};
use crate::sys;
use crate::sys::sc;
use core::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};

pub const CLONE_VM: usize = 0x100;
pub const CLONE_FS: usize = 0x200;
pub const CLONE_FILES: usize = 0x400;
pub const CLONE_SIGHAND: usize = 0x800;
pub const CLONE_THREAD: usize = 0x10000;
pub const CLONE_SYSVSEM: usize = 0x40000;
pub const CLONE_CHILD_SETTID: usize = 0x01000000;
pub const CLONE_CHILD_CLEARTID: usize = 0x00200000;

const FUTEX_WAIT: usize = 0;
const FUTEX_WAKE: usize = 1;

unsafe fn futex_wait(addr: *const AtomicI32, val: i32) {
    // NULL timeout: block until woken. A {0,0} timeout returns ETIMEDOUT
    // immediately, turning every wait (join/mutex/cond) into a busy-spin
    // that starves the threads it is waiting for on small machines.
    let _ = sc(
        sys::SYS_FUTEX,
        addr as usize,
        FUTEX_WAIT,
        val as usize,
        0,
        0,
        0,
    );
}
unsafe fn futex_wake(addr: *const AtomicI32, n: i32) {
    let _ = sc(sys::SYS_FUTEX, addr as usize, FUTEX_WAKE, n as usize, 0, 0, 0);
}

pub const PTHREAD_KEYS_MAX: usize = 64;

pub struct Thread {
    pub tid: i64,
    // Kernel writes the tid here before the child runs (CLONE_CHILD_SETTID)
    // and clears it to 0 + futex-wakes it when the child exits
    // (CLONE_CHILD_CLEARTID). join waits for 0 before freeing the stack:
    // the done flag alone races, because the thread sets it and only then
    // calls _exit on the very stack join would unmap.
    pub ctid: AtomicI32,
    pub func: Option<extern "C" fn(*mut u8) -> *mut u8>,
    pub arg: *mut u8,
    pub retval: *mut u8,
    pub done: AtomicI32,
    pub detached: AtomicI32,
    pub joinable: AtomicI32,
    pub stack: *mut u8,
    pub stack_size: usize,
    pub tls: [usize; PTHREAD_KEYS_MAX],
    pub next: *mut Thread,
}

static mut THREADS: *mut Thread = core::ptr::null_mut();
// Guards THREADS list structure: create inserts, join unlinks+frees, and
// current() traverses from any thread. Without it those race each other.
static THREADS_LOCK: AtomicBool = AtomicBool::new(false);
unsafe fn threads_lock() {
    while THREADS_LOCK
        .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
}
unsafe fn threads_unlock() {
    THREADS_LOCK.store(false, Ordering::Release);
}
static KEYS: [AtomicI32; PTHREAD_KEYS_MAX] = [const { AtomicI32::new(0) }; PTHREAD_KEYS_MAX];
// Destructor fn pointers are full-width: storing them in u32 truncates
// the address on x86_64 and segfaults when a destructor is set.
static KEY_DTORS: [AtomicUsize; PTHREAD_KEYS_MAX] = [const { AtomicUsize::new(0) }; PTHREAD_KEYS_MAX];
static mut MAIN_TLS: [usize; PTHREAD_KEYS_MAX] = [0; PTHREAD_KEYS_MAX];
static MAIN_DONE: AtomicI32 = AtomicI32::new(2);
static mut MAIN_THREAD: Thread = Thread {
    tid: 0,
    ctid: AtomicI32::new(0),
    func: None,
    arg: core::ptr::null_mut(),
    retval: core::ptr::null_mut(),
    done: AtomicI32::new(2),
    detached: AtomicI32::new(1),
    joinable: AtomicI32::new(0),
    stack: core::ptr::null_mut(),
    stack_size: 0,
    tls: [0; PTHREAD_KEYS_MAX],
    next: core::ptr::null_mut(),
};

core::arch::global_asm!(
    r#"
    .section .text
    .globl __air_clone
    .type __air_clone, @function
/* extern "C" fn __air_clone(func: usize, arg: usize, stack_top: usize,
                            flags: usize, ptid: usize, ctid: usize) -> i64 */
__air_clone:
    /* rdi=func, rsi=arg, rdx=stack_top, rcx=flags, r8=ptid, r9=ctid */
    sub rdx, 16
    mov [rdx], rdi
    mov [rdx+8], rsi
    mov rsi, rdx            /* stack for child */
    mov r10, r9             /* ctid (clone arg 4) */
    mov rdx, r8             /* ptid (clone arg 3) */
    mov rdi, rcx            /* flags */
    xor r8d, r8d            /* tls = 0 */
    mov eax, 56             /* SYS_clone */
    syscall
    test rax, rax
    jnz .Lclone_parent
    /* child: rsp still points at our prepared frame? set explicitly */
    mov rax, 56             /* unreachable, keep register use explicit */
    /* recover frame from stack_top - 16: stored in rsi? rsi was stack base; use it */
    mov rsp, rsi
    mov rdi, [rsp+8]
    mov rax, [rsp]
    xor ebp, ebp
    call rax
    mov edi, eax
    mov eax, 60             /* SYS_exit */
    syscall
    hlt
.Lclone_parent:
    ret
    .size __air_clone, .-__air_clone
    .section .note.GNU-stack,"",@progbits
"#
);

extern "C" {
    fn __air_clone(func: usize, arg: usize, stack_top: usize, flags: usize, ptid: usize, ctid: usize) -> i64;
}

pub type pthread_t = *mut Thread;

unsafe fn current() -> *mut Thread {
    let tid = sys::gettid_raw();
    let main = &raw mut MAIN_THREAD;
    if (*main).tid == 0 {
        (*main).tid = sys::getpid() as i64;
    }
    if tid as i64 == (*main).tid {
        return main;
    }
    threads_lock();
    let mut p = THREADS;
    let mut found = main;
    while !p.is_null() {
        if (*p).tid == tid as i64 {
            found = p;
            break;
        }
        p = (*p).next;
    }
    threads_unlock();
    found
}

extern "C" fn thread_trampoline(arg: *mut u8) -> *mut u8 {
  unsafe {
    let t = arg as *mut Thread;
    // The parent stores tid only after clone returns; a fast child calling
    // pthread_self/setspecific before that would not find itself in the
    // thread list and would be mistaken for the main thread.
    (*t).tid = sys::gettid_raw() as i64;
    let func = (*t).func.take();
    let farg = (*t).arg;
    let rv = if let Some(f) = func { f(farg) } else { core::ptr::null_mut() };
    (*t).retval = rv;
    // run thread-specific destructors
    for i in 0..PTHREAD_KEYS_MAX {
        let v = (*t).tls[i];
        if v != 0 {
            (*t).tls[i] = 0;
            let d = KEY_DTORS[i].load(Ordering::Relaxed);
            if d != 0 {
                let f: extern "C" fn(*mut u8) = core::mem::transmute(d);
                f(v as *mut u8);
            }
        }
    }
    (*t).done.store(1, Ordering::Release);
    futex_wake(&(*t).done, 1);
    sys::_exit(0)
  }
}

#[no_mangle]
pub unsafe extern "C" fn pthread_create(
    thread: *mut pthread_t,
    attr: *const u8,
    start: Option<extern "C" fn(*mut u8) -> *mut u8>,
    arg: *mut u8,
) -> i32 {
    let _ = attr;
    let some = start.unwrap_or(thread_trampoline);
    let stack_size: usize = 512 * 1024;
    let stack = sys::mmap(
        core::ptr::null_mut(),
        stack_size,
        sys::PROT_READ | sys::PROT_WRITE,
        sys::MAP_PRIVATE | sys::MAP_ANONYMOUS,
        -1,
        0,
    );
    if stack == sys::MAP_FAILED {
        return EAGAIN;
    }
    let t = calloc(1, core::mem::size_of::<Thread>()) as *mut Thread;
    if t.is_null() {
        sys::munmap(stack, stack_size);
        return EAGAIN;
    }
    (*t).func = Some(some);
    (*t).arg = arg;
    (*t).done.store(0, Ordering::Relaxed);
    (*t).detached.store(0, Ordering::Relaxed);
    (*t).joinable.store(1, Ordering::Relaxed);
    (*t).stack = stack;
    (*t).stack_size = stack_size;
    threads_lock();
    (*t).next = THREADS;
    THREADS = t;
    threads_unlock();
    let stack_top = ((stack as usize + stack_size) & !15usize) as *mut u8;
    let flags = CLONE_VM
        | CLONE_FS
        | CLONE_FILES
        | CLONE_SIGHAND
        | CLONE_THREAD
        | CLONE_SYSVSEM
        | CLONE_CHILD_SETTID
        | CLONE_CHILD_CLEARTID;
    let ctid_addr = &(*t).ctid as *const AtomicI32 as usize;
    let tid = __air_clone(
        thread_trampoline as usize,
        t as usize,
        stack_top as usize,
        flags,
        ctid_addr,
        ctid_addr,
    );
    if tid < 0 {
        threads_lock();
        let mut pp: *mut *mut Thread = &raw mut THREADS;
        while !(*pp).is_null() {
            if *pp == t {
                *pp = (*t).next;
                break;
            }
            pp = &mut (*(*pp)).next;
        }
        threads_unlock();
        free(t as *mut u8);
        sys::munmap(stack, stack_size);
        set_errno((-tid) as i32);
        return EAGAIN;
    }
    (*t).tid = tid;
    if !thread.is_null() {
        *thread = t;
    }
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_join(th: pthread_t, retval: *mut *mut u8) -> i32 {
    if th.is_null() || th == (&raw mut MAIN_THREAD) {
        return EINVAL;
    }
    while (*th).done.load(Ordering::Acquire) == 0 {
        futex_wait(&(*th).done, 0);
    }
    // done is set before the thread's final _exit; freeing its stack now
    // would unmap the stack it is still running on. The kernel clears ctid
    // (and futex-wakes it) only once the thread has really exited.
    loop {
        let v = (*th).ctid.load(Ordering::Acquire);
        if v == 0 {
            break;
        }
        futex_wait(&(*th).ctid, v);
    }
    if !retval.is_null() {
        *retval = (*th).retval;
    }
    // unlink
    threads_lock();
    let mut pp: *mut *mut Thread = &raw mut THREADS;
    while !(*pp).is_null() {
        if *pp == th {
            *pp = (*th).next;
            break;
        }
        pp = &mut (*(*pp)).next;
    }
    threads_unlock();
    if !(*th).stack.is_null() {
        sys::munmap((*th).stack, (*th).stack_size);
    }
    free(th as *mut u8);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_detach(th: pthread_t) -> i32 {
    if th.is_null() {
        return EINVAL;
    }
    (*th).detached.store(1, Ordering::Release);
    0
}

#[no_mangle]
pub unsafe extern "C" fn pthread_self() -> pthread_t {
    current()
}

#[no_mangle]
pub unsafe extern "C" fn pthread_equal(a: pthread_t, b: pthread_t) -> i32 {
    (a == b) as i32
}
#[no_mangle]
pub unsafe extern "C" fn pthread_exit(retval: *mut u8) -> ! {
    let t = current();
    (*t).retval = retval;
    (*t).done.store(1, Ordering::Release);
    futex_wake(&(*t).done, 1);
    sys::_exit(0)
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_init(attr: *mut u8) -> i32 {
    if !attr.is_null() {
        for i in 0..56 {
            *attr.add(i) = 0;
        }
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_destroy(_attr: *mut u8) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setstacksize(_attr: *mut u8, _size: usize) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setdetachstate(_attr: *mut u8, _state: i32) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_setstack(_a: *mut u8, _addr: *mut u8, _size: usize) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_getstacksize(_a: *mut u8, size: *mut usize) -> i32 {
    if !size.is_null() {
        *size = 512 * 1024;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_attr_getdetachstate(_a: *mut u8, state: *mut i32) -> i32 {
    if !state.is_null() {
        *state = 0;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_setname_np(_th: pthread_t, _name: *const u8) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_getname_np(_th: pthread_t, name: *mut u8, len: usize) -> i32 {
    if len > 0 && !name.is_null() {
        *name = 0;
    }
    0
}

// ---- mutex -----------------------------------------------------------------

#[repr(C)]
pub struct PthreadMutex {
    lock: AtomicI32,
    kind: AtomicI32,
    owner: AtomicI32,
    count: AtomicI32,
}
#[no_mangle]
pub extern "C" fn pthread_mutex_init(m: *mut PthreadMutex, attr: *const u8) -> i32 {
    if m.is_null() {
        return EINVAL;
    }
    unsafe {
        (*m).lock = AtomicI32::new(0);
        (*m).kind = AtomicI32::new(if attr.is_null() { 0 } else { *attr as i32 });
        (*m).owner = AtomicI32::new(0);
        (*m).count = AtomicI32::new(0);
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_destroy(m: *mut PthreadMutex) -> i32 {
    if m.is_null() {
        return EINVAL;
    }
    if (*m).lock.load(Ordering::Relaxed) != 0 {
        return EBUSY;
    }
    0
}
unsafe fn mutex_lock_impl(m: *mut PthreadMutex) -> i32 {
    if m.is_null() {
        return EINVAL;
    }
    let me = sys::gettid_raw() as i32;
    // recursive mutex (kind bit 0x10 = PTHREAD_MUTEX_RECURSIVE_NP)
    if (*m).kind.load(Ordering::Relaxed) == 1 || ((*m).kind.load(Ordering::Relaxed) & 0x10) != 0 {
        if (*m).owner.load(Ordering::Relaxed) == me && (*m).lock.load(Ordering::Relaxed) != 0 {
            (*m).count.fetch_add(1, Ordering::Relaxed);
            return 0;
        }
    }
    if (*m)
        .lock
        .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        (*m).owner.store(me, Ordering::Relaxed);
        return 0;
    }
    let mut c = 1i32;
    loop {
        if c == 0 {
            (*m).owner.store(me, Ordering::Relaxed);
            return 0;
        }
        if (*m).lock.swap(2, Ordering::Acquire) == 0 {
            (*m).owner.store(me, Ordering::Relaxed);
            return 0;
        }
        futex_wait(&(*m).lock, 2);
        c = (*m).lock.swap(2, Ordering::Acquire);
    }
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_lock(m: *mut PthreadMutex) -> i32 {
    mutex_lock_impl(m)
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_trylock(m: *mut PthreadMutex) -> i32 {
    if m.is_null() {
        return EINVAL;
    }
    if (*m).lock.load(Ordering::Relaxed) == 2 {
        return EBUSY;
    }
    if (*m)
        .lock
        .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        (*m).owner.store(sys::gettid_raw() as i32, Ordering::Relaxed);
        0
    } else {
        EBUSY
    }
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_unlock(m: *mut PthreadMutex) -> i32 {
    if m.is_null() {
        return EINVAL;
    }
    if (*m).kind.load(Ordering::Relaxed) == 1 || ((*m).kind.load(Ordering::Relaxed) & 0x10) != 0 {
        if (*m).count.load(Ordering::Relaxed) > 0 {
            (*m).count.fetch_sub(1, Ordering::Relaxed);
            return 0;
        }
    }
    (*m).owner.store(0, Ordering::Relaxed);
    if (*m).lock.swap(0, Ordering::Release) == 2 {
        futex_wake(&(*m).lock, 1);
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_mutex_timedlock(m: *mut PthreadMutex, _ts: *const sys::Timespec) -> i32 {
    mutex_lock_impl(m)
}
#[no_mangle]
pub extern "C" fn pthread_mutexattr_init(attr: *mut u8) -> i32 {
    unsafe {
        if !attr.is_null() {
            *attr = 0;
        }
    }
    0
}
#[no_mangle]
pub extern "C" fn pthread_mutexattr_destroy(_attr: *mut u8) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn pthread_mutexattr_settype(attr: *mut u8, kind: i32) -> i32 {
    unsafe {
        if !attr.is_null() {
            *attr = kind as u8;
        }
    }
    0
}
#[no_mangle]
pub extern "C" fn pthread_mutexattr_setpshared(_attr: *mut u8, _v: i32) -> i32 {
    0
}

// ---- condition variables ---------------------------------------------------

#[repr(C)]
pub struct PthreadCond {
    seq: AtomicI32,
}
#[no_mangle]
pub extern "C" fn pthread_cond_init(c: *mut PthreadCond, _attr: *const u8) -> i32 {
    unsafe {
        if c.is_null() {
            return EINVAL;
        }
        (*c).seq = AtomicI32::new(0);
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_cond_destroy(_c: *mut PthreadCond) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_cond_wait(c: *mut PthreadCond, m: *mut PthreadMutex) -> i32 {
    if c.is_null() || m.is_null() {
        return EINVAL;
    }
    let seq = (*c).seq.load(Ordering::Acquire);
    pthread_mutex_unlock(m);
    while (*c).seq.load(Ordering::Acquire) == seq {
        futex_wait(&(*c).seq, seq);
    }
    pthread_mutex_lock(m);
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_cond_timedwait(
    c: *mut PthreadCond,
    m: *mut PthreadMutex,
    abstime: *const sys::Timespec,
) -> i32 {
    if c.is_null() || m.is_null() || abstime.is_null() {
        return EINVAL;
    }
    let seq = (*c).seq.load(Ordering::Acquire);
    pthread_mutex_unlock(m);
    loop {
        let mut now = sys::Timespec { tv_sec: 0, tv_nsec: 0 };
        sys::clock_gettime(0, &mut now);
        if now.tv_sec > (*abstime).tv_sec
            || (now.tv_sec == (*abstime).tv_sec && now.tv_nsec >= (*abstime).tv_nsec)
        {
            pthread_mutex_lock(m);
            return ETIMEDOUT;
        }
        if (*c).seq.load(Ordering::Acquire) != seq {
            break;
        }
        let mut rel = sys::Timespec {
            tv_sec: (*abstime).tv_sec - now.tv_sec,
            tv_nsec: (*abstime).tv_nsec - now.tv_nsec,
        };
        if rel.tv_nsec < 0 {
            rel.tv_sec -= 1;
            rel.tv_nsec += 1000000000;
        }
        let _ = sc(
            sys::SYS_FUTEX,
            &(*c).seq as *const _ as usize,
            FUTEX_WAIT,
            seq as usize,
            &rel as *const _ as usize,
            0,
            0,
        );
    }
    pthread_mutex_lock(m);
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_cond_signal(c: *mut PthreadCond) -> i32 {
    if c.is_null() {
        return EINVAL;
    }
    (*c).seq.fetch_add(1, Ordering::Release);
    futex_wake(&(*c).seq, 1);
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_cond_broadcast(c: *mut PthreadCond) -> i32 {
    if c.is_null() {
        return EINVAL;
    }
    (*c).seq.fetch_add(1, Ordering::Release);
    futex_wake(&(*c).seq, i32::MAX);
    0
}
#[no_mangle]
pub extern "C" fn pthread_condattr_init(attr: *mut u8) -> i32 {
    unsafe {
        if !attr.is_null() {
            *attr = 0;
        }
    }
    0
}
#[no_mangle]
pub extern "C" fn pthread_condattr_destroy(_a: *mut u8) -> i32 {
    0
}
#[no_mangle]
pub extern "C" fn pthread_condattr_setclock(_a: *mut u8, _clk: i32) -> i32 {
    0
}

// ---- read/write locks ------------------------------------------------------

#[repr(C)]
pub struct PthreadRwlock {
    state: AtomicI32, // -1 writer held, >0 readers, 0 free
}
#[no_mangle]
pub extern "C" fn pthread_rwlock_init(l: *mut PthreadRwlock, _attr: *const u8) -> i32 {
    unsafe {
        if l.is_null() {
            return EINVAL;
        }
        (*l).state = AtomicI32::new(0);
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_destroy(_l: *mut PthreadRwlock) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_rdlock(l: *mut PthreadRwlock) -> i32 {
    if l.is_null() {
        return EINVAL;
    }
    loop {
        let s = (*l).state.load(Ordering::Acquire);
        if s >= 0 {
            if (*l)
                .state
                .compare_exchange(s, s + 1, Ordering::Acquire, Ordering::Relaxed)
                .is_ok()
            {
                return 0;
            }
        } else {
            futex_wait(&(*l).state, s);
        }
    }
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_tryrdlock(l: *mut PthreadRwlock) -> i32 {
    if l.is_null() {
        return EINVAL;
    }
    let s = (*l).state.load(Ordering::Acquire);
    if s >= 0
        && (*l)
            .state
            .compare_exchange(s, s + 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
    {
        0
    } else {
        EBUSY
    }
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_wrlock(l: *mut PthreadRwlock) -> i32 {
    if l.is_null() {
        return EINVAL;
    }
    loop {
        if (*l)
            .state
            .compare_exchange(0, -1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            return 0;
        }
        let s = (*l).state.load(Ordering::Relaxed);
        futex_wait(&(*l).state, s);
    }
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_trywrlock(l: *mut PthreadRwlock) -> i32 {
    if l.is_null() {
        return EINVAL;
    }
    if (*l)
        .state
        .compare_exchange(0, -1, Ordering::Acquire, Ordering::Relaxed)
        .is_ok()
    {
        0
    } else {
        EBUSY
    }
}
#[no_mangle]
pub unsafe extern "C" fn pthread_rwlock_unlock(l: *mut PthreadRwlock) -> i32 {
    if l.is_null() {
        return EINVAL;
    }
    loop {
        let s = (*l).state.load(Ordering::Acquire);
        if s == -1 {
            if (*l)
                .state
                .compare_exchange(-1, 0, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
            {
                futex_wake(&(*l).state, i32::MAX);
            }
            break;
        } else if s > 0 {
            if (*l)
                .state
                .compare_exchange(s, s - 1, Ordering::AcqRel, Ordering::Relaxed)
                .is_ok()
            {
                if s == 1 {
                    futex_wake(&(*l).state, 1);
                }
                break;
            }
        } else {
            break;
        }
    }
    0
}

// ---- once ------------------------------------------------------------------

#[repr(C)]
pub struct PthreadOnce {
    state: AtomicI32, // 0 fresh, 1 running, 2 done
}
#[no_mangle]
pub extern "C" fn pthread_once(once: *mut PthreadOnce, init: Option<extern "C" fn()>) -> i32 {
    unsafe {
        if once.is_null() {
            return EINVAL;
        }
        if (*once).state.load(Ordering::Acquire) == 2 {
            return 0;
        }
        if (*once)
            .state
            .compare_exchange(0, 1, Ordering::Acquire, Ordering::Relaxed)
            .is_ok()
        {
            if let Some(f) = init {
                f();
            }
            (*once).state.store(2, Ordering::Release);
            futex_wake(&(*once).state, i32::MAX);
        } else {
            while (*once).state.load(Ordering::Acquire) != 2 {
                futex_wait(&(*once).state, 1);
            }
        }
    }
    0
}
pub const PTHREAD_ONCE_INIT: PthreadOnce = PthreadOnce { state: AtomicI32::new(0) };

// ---- barriers --------------------------------------------------------------

#[repr(C)]
pub struct PthreadBarrier {
    count: i32,
    waiting: i32,
    generation: i32,
}
#[no_mangle]
pub unsafe extern "C" fn pthread_barrier_init(b: *mut PthreadBarrier, _attr: *const u8, count: u32) -> i32 {
    if b.is_null() || count == 0 {
        return EINVAL;
    }
    (*b).count = count as i32;
    (*b).waiting = 0;
    (*b).generation = 0;
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_barrier_destroy(_b: *mut PthreadBarrier) -> i32 {
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_barrier_wait(b: *mut PthreadBarrier) -> i32 {
    let g = (*b).generation;
    (*b).waiting += 1;
    if (*b).waiting >= (*b).count {
        (*b).waiting = 0;
        (*b).generation += 1;
        return 0;
    }
    while (*b).generation == g {
        core::hint::spin_loop();
    }
    0
}

// ---- thread-specific data --------------------------------------------------

#[no_mangle]
pub unsafe extern "C" fn pthread_key_create(key: *mut u32, destructor: Option<extern "C" fn(*mut u8)>) -> i32 {
    for i in 0..PTHREAD_KEYS_MAX {
        if KEYS[i]
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Relaxed)
            .is_ok()
        {
            if let Some(d) = destructor {
                KEY_DTORS[i].store(d as usize, Ordering::Relaxed);
            } else {
                KEY_DTORS[i].store(0, Ordering::Relaxed);
            }
            *key = i as u32;
            return 0;
        }
    }
    EAGAIN
}
#[no_mangle]
pub unsafe extern "C" fn pthread_key_delete(key: u32) -> i32 {
    if (key as usize) >= PTHREAD_KEYS_MAX {
        return EINVAL;
    }
    KEYS[key as usize].store(0, Ordering::Relaxed);
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_setspecific(key: u32, value: *const u8) -> i32 {
    if (key as usize) >= PTHREAD_KEYS_MAX {
        return EINVAL;
    }
    let t = current();
    if t == (&raw mut MAIN_THREAD) {
        MAIN_TLS[key as usize] = value as usize;
    } else {
        (*t).tls[key as usize] = value as usize;
    }
    0
}
#[no_mangle]
pub unsafe extern "C" fn pthread_getspecific(key: u32) -> *mut u8 {
    if (key as usize) >= PTHREAD_KEYS_MAX {
        return core::ptr::null_mut();
    }
    let t = current();
    if t == (&raw mut MAIN_THREAD) {
        MAIN_TLS[key as usize] as *mut u8
    } else {
        (*t).tls[key as usize] as *mut u8
    }
}

pub unsafe fn __air_pthread_init() {
    MAIN_THREAD.tid = sys::getpid() as i64;
    let _ = &MAIN_DONE;
    let _ = malloc(0);
}

