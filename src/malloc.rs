//! malloc / free family for AirLibc.
//!
//! An mmap-backed size-class allocator with coalescing of free blocks and a
//! simple spin lock. Large allocations (>= 64 KiB) get their own mapping.

use crate::errno::*;
use crate::string::{memcpy, memset};
use crate::sys::{mmap, munmap, MAP_ANONYMOUS, MAP_PRIVATE, MAP_FAILED, PROT_READ, PROT_WRITE};
use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicBool, Ordering};

const ALIGN: usize = 16;
const HEADER: usize = 16;
const MIN_BLOCK: usize = 32;
const LARGE: usize = 64 * 1024;
const CHUNK: usize = 256 * 1024;

#[repr(C)]
struct Header {
    size: usize,
    next: *mut Header,
}

struct Heap {
    free_head: *mut u8,
    free_tail: *mut u8,
    chunks: *mut *mut u8,
    chunk_count: usize,
    chunk_cap: usize,
}

struct LockedHeap(UnsafeCell<Heap>);
unsafe impl Sync for LockedHeap {}

static LOCK: AtomicBool = AtomicBool::new(false);
static HEAP: LockedHeap = LockedHeap(UnsafeCell::new(Heap {
    free_head: core::ptr::null_mut(),
    free_tail: core::ptr::null_mut(),
    chunks: core::ptr::null_mut(),
    chunk_count: 0,
    chunk_cap: 0,
}));

#[inline]
unsafe fn lock() {
    while LOCK
        .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
        .is_err()
    {
        core::hint::spin_loop();
    }
}
#[inline]
unsafe fn unlock() {
    LOCK.store(false, Ordering::Release);
}

#[inline]
fn align_up(n: usize, a: usize) -> usize {
    (n + a - 1) & !(a - 1)
}

unsafe fn new_chunk(size: usize) -> *mut u8 {
    let p = mmap(
        core::ptr::null_mut(),
        size,
        PROT_READ | PROT_WRITE,
        MAP_PRIVATE | MAP_ANONYMOUS,
        -1,
        0,
    );
    if p == MAP_FAILED {
        return core::ptr::null_mut();
    }
    p
}

unsafe fn heap_add_free(h: &mut Heap, ptr: *mut u8, size: usize) {
    let hdr = ptr as *mut Header;
    (*hdr).size = size;
    (*hdr).next = core::ptr::null_mut();
    if h.free_head.is_null() {
        h.free_head = ptr;
        h.free_tail = ptr;
        return;
    }
    // Insert sorted by address and coalesce neighbours.
    let mut prev: *mut u8 = core::ptr::null_mut();
    let mut cur = h.free_head;
    while !cur.is_null() && (cur as usize) < (ptr as usize) {
        prev = cur;
        cur = (*(cur as *mut Header)).next as *mut u8;
    }
    (*(ptr as *mut Header)).next = cur as *mut Header;
    if prev.is_null() {
        h.free_head = ptr;
    } else {
        (*(prev as *mut Header)).next = ptr as *mut Header;
    }
    if cur.is_null() {
        h.free_tail = ptr;
    }
    // coalesce with next
    if !cur.is_null() && ptr as usize + (*(ptr as *mut Header)).size == cur as usize {
        let cur_sz = (*(cur as *mut Header)).size;
        (*(ptr as *mut Header)).size += cur_sz;
        (*(ptr as *mut Header)).next = (*(cur as *mut Header)).next;
        if h.free_tail == cur {
            h.free_tail = ptr;
        }
    }
    // coalesce with prev
    if !prev.is_null() && prev as usize + (*(prev as *mut Header)).size == ptr as usize {
        let psz = (*(prev as *mut Header)).size;
        let pnext = (*(ptr as *mut Header)).next;
        let new_sz = psz + (*(ptr as *mut Header)).size;
        (*(prev as *mut Header)).size = new_sz;
        (*(prev as *mut Header)).next = pnext;
        if h.free_tail == ptr {
            h.free_tail = prev;
        }
    }
}

unsafe fn grow(h: &mut Heap, need: usize) -> bool {
    let size = if need + HEADER > CHUNK {
        align_up(need + HEADER + 4096, 4096)
    } else {
        CHUNK
    };
    let p = new_chunk(size);
    if p.is_null() {
        return false;
    }
    heap_add_free(h, p, size);
    h.chunk_count += 1;
    true
}

unsafe fn alloc_locked(h: &mut Heap, size: usize) -> *mut u8 {
    let need = align_up(size.max(MIN_BLOCK), ALIGN);
    let mut tries = 0;
    loop {
        let mut prev: *mut u8 = core::ptr::null_mut();
        let mut cur = h.free_head;
        while !cur.is_null() {
            let csz = (*(cur as *mut Header)).size;
            if csz >= need + HEADER {
                let next = (*(cur as *mut Header)).next as *mut u8;
                let remain = csz - need - HEADER;
                // detach cur from the free list
                if prev.is_null() {
                    h.free_head = next;
                } else {
                    (*(prev as *mut Header)).next = next as *mut Header;
                }
                if h.free_tail == cur {
                    h.free_tail = prev;
                }
                (*(cur as *mut Header)).size = need;
                (*(cur as *mut Header)).next = core::ptr::null_mut();
                if remain >= MIN_BLOCK {
                    heap_add_free(h, cur.add(HEADER + need), remain);
                }
                return cur.add(HEADER);
            }
            prev = cur;
            cur = (*(cur as *mut Header)).next as *mut u8;
        }
        if tries == 0 && grow(h, need) {
            tries += 1;
            continue;
        }
        return core::ptr::null_mut();
    }
}

#[no_mangle]
pub unsafe extern "C" fn malloc(size: usize) -> *mut u8 {
    if size == 0 {
        return malloc(1);
    }
    if size >= LARGE {
        let total = align_up(size + HEADER, 4096);
        let p = new_chunk(total);
        if p.is_null() {
            set_errno(ENOMEM);
            return core::ptr::null_mut();
        }
        *(p as *mut Header) = Header {
            size: total | 1, // low bit marks a direct mapping
            next: p as *mut Header,
        };
        return p.add(HEADER);
    }
    lock();
    let h = &mut *HEAP.0.get();
    let p = alloc_locked(h, size);
    unlock();
    if p.is_null() {
        set_errno(ENOMEM);
    }
    p
}

#[no_mangle]
pub unsafe extern "C" fn free(ptr: *mut u8) {
    if ptr.is_null() {
        return;
    }
    let hdr = ptr.sub(HEADER) as *mut Header;
    if (*hdr).size & 1 != 0 {
        let total = (*hdr).size & !1usize;
        let base = (*hdr).next as *mut u8;
        munmap(base, total);
        return;
    }
    lock();
    let h = &mut *HEAP.0.get();
    let sz = (*hdr).size;
    heap_add_free(h, hdr as *mut u8, sz + HEADER);
    unlock();
}

#[no_mangle]
pub unsafe extern "C" fn calloc(n: usize, size: usize) -> *mut u8 {
    let mut total = match n.checked_mul(size) {
        Some(t) => t,
        None => {
            set_errno(ENOMEM);
            return core::ptr::null_mut();
        }
    };
    if total == 0 {
        total = 1;
    }
    let p = malloc(total);
    if !p.is_null() {
        memset(p, 0, total);
    }
    p
}

#[no_mangle]
pub unsafe extern "C" fn realloc(ptr: *mut u8, size: usize) -> *mut u8 {
    if ptr.is_null() {
        return malloc(size);
    }
    if size == 0 {
        free(ptr);
        return core::ptr::null_mut();
    }
    let hdr = ptr.sub(HEADER) as *mut Header;
    let old_flag = (*hdr).size & 1;
    let old_size = ((*hdr).size & !1usize).saturating_sub(HEADER);
    if old_flag == 0 && old_size >= size && old_size < size + MIN_BLOCK * 2 {
        return ptr;
    }
    let p = malloc(size);
    if p.is_null() {
        return core::ptr::null_mut();
    }
    let copy = if old_size < size { old_size } else { size };
    memcpy(p, ptr, copy);
    free(ptr);
    p
}

#[no_mangle]
pub unsafe extern "C" fn reallocarray(ptr: *mut u8, n: usize, size: usize) -> *mut u8 {
    match n.checked_mul(size) {
        Some(t) => realloc(ptr, t),
        None => {
            set_errno(ENOMEM);
            core::ptr::null_mut()
        }
    }
}

#[no_mangle]
pub unsafe extern "C" fn memalign(alignment: usize, size: usize) -> *mut u8 {
    if alignment <= ALIGN {
        return malloc(size);
    }
    let a = if alignment.is_power_of_two() {
        alignment
    } else {
        align_up(alignment, 16).next_power_of_two()
    };
    if a < HEADER {
        return malloc(size);
    }
    let total = align_up(size + a + HEADER + ALIGN, 4096);
    let base = new_chunk(total);
    if base.is_null() {
        set_errno(ENOMEM);
        return core::ptr::null_mut();
    }
    let addr = base as usize + HEADER;
    let aligned = (addr + a - 1) & !(a - 1);
    let hdr = (aligned - HEADER) as *mut Header;
    *hdr = Header {
        size: total | 1,
        next: base as *mut Header,
    };
    aligned as *mut u8
}

#[no_mangle]
pub unsafe extern "C" fn aligned_alloc(alignment: usize, size: usize) -> *mut u8 {
    memalign(alignment, size)
}

#[no_mangle]
pub unsafe extern "C" fn posix_memalign(memptr: *mut *mut u8, alignment: usize, size: usize) -> i32 {
    if alignment < core::mem::size_of::<usize>() || !alignment.is_power_of_two() || (alignment % core::mem::size_of::<usize>()) != 0 {
        return EINVAL;
    }
    let p = memalign(alignment, size);
    if p.is_null() {
        return ENOMEM;
    }
    *memptr = p;
    0
}

#[no_mangle]
pub unsafe extern "C" fn valloc(size: usize) -> *mut u8 {
    memalign(4096, size)
}

#[no_mangle]
pub unsafe extern "C" fn malloc_usable_size(ptr: *mut u8) -> usize {
    if ptr.is_null() {
        return 0;
    }
    let hdr = ptr.sub(HEADER) as *mut Header;
    ((*hdr).size & !1usize).saturating_sub(HEADER)
}

pub unsafe fn __air_free(p: *mut u8) {
    free(p);
}
