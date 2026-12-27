//! Keeps secrets from lying around in memory: whatever the program lets go of is written over right away. `Secret` does that
//! for itself, but copies also end up in buffers and in SQLite.

use rusqlite::ffi;
use std::alloc::{GlobalAlloc, Layout, System, alloc, dealloc, realloc};
use std::ffi::{c_int, c_void};

struct Wiping;

// SAFETY: everything is handed on to the system as it is. Memory is only written to while it's still ours.
unsafe impl GlobalAlloc for Wiping {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        unsafe { System.alloc(l) }
    }

    unsafe fn alloc_zeroed(&self, l: Layout) -> *mut u8 {
        unsafe { System.alloc_zeroed(l) }
    }

    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe {
            p.write_bytes(0, l.size());
            // Without this the compiler may leave the writing out, because nobody reads it.
            std::hint::black_box(p);
            System.dealloc(p, l)
        }
    }
}

#[global_allocator]
static WIPING: Wiping = Wiping;

/// SQLite doesn't say how big something is when it lets go of it, so the size is kept in front.
const HEAD: usize = 16;

fn layout(n: usize) -> Layout {
    Layout::from_size_align(n + HEAD, HEAD).unwrap_or(Layout::new::<u128>())
}

unsafe extern "C" fn get(n: c_int) -> *mut c_void {
    unsafe {
        let p = alloc(layout(n as usize));
        if p.is_null() {
            return p.cast();
        }
        p.cast::<usize>().write(n as usize);
        p.add(HEAD).cast()
    }
}

unsafe extern "C" fn size(p: *mut c_void) -> c_int {
    if p.is_null() { 0 } else { unsafe { p.cast::<u8>().sub(HEAD).cast::<usize>().read() as c_int } }
}

unsafe extern "C" fn free(p: *mut c_void) {
    if !p.is_null() {
        unsafe { dealloc(p.cast::<u8>().sub(HEAD), layout(size(p) as usize)) }
    }
}

unsafe extern "C" fn resize(p: *mut c_void, n: c_int) -> *mut c_void {
    unsafe {
        let new = realloc(p.cast::<u8>().sub(HEAD), layout(size(p) as usize), n as usize + HEAD);
        if new.is_null() {
            return new.cast();
        }
        new.cast::<usize>().write(n as usize);
        new.add(HEAD).cast()
    }
}

unsafe extern "C" fn round(n: c_int) -> c_int {
    (n + 7) & !7
}
unsafe extern "C" fn begin(_: *mut c_void) -> c_int {
    ffi::SQLITE_OK
}
unsafe extern "C" fn end(_: *mut c_void) {}

/// Gives SQLite the same memory. This has to come before anything opens a database.
pub fn start() {
    let methods = ffi::sqlite3_mem_methods {
        xMalloc: Some(get),
        xFree: Some(free),
        xRealloc: Some(resize),
        xSize: Some(size),
        xRoundup: Some(round),
        xInit: Some(begin),
        xShutdown: Some(end),
        pAppData: std::ptr::null_mut(),
    };
    // SAFETY: nothing uses SQLite yet, and it makes its own copy of the methods. When it doesn't take them it keeps its own.
    unsafe {
        ffi::sqlite3_config(ffi::SQLITE_CONFIG_MALLOC, &raw const methods);
        // Counting memory means that all threads wait for each other, and nobody reads the numbers.
        ffi::sqlite3_config(ffi::SQLITE_CONFIG_MEMSTATUS, 0 as c_int);
    }
}
