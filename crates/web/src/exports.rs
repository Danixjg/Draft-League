//! What the page calls (`ui/src/web/backend.ts`). WebAssembly functions pass only
//! numbers, so text and data go through two buffers the page reads and writes itself:
//! `input(length)` gives the address to write a request to, `open` or `call` answers it
//! and gives the answer's length, and `output` its address.
//!
//! Each call copies its buffers, so no address is used after the memory it points to
//! may have moved.
#![allow(unsafe_code)] // Only for `no_mangle`: the page finds these functions by name.

use crate::Page;
use std::cell::RefCell;

#[derive(Default)]
struct Shared {
    page: Page,
    input: Vec<u8>,
    output: Vec<u8>,
}

thread_local! {
    static SHARED: RefCell<Shared> = RefCell::default();
}

impl Shared {
    fn answer(&mut self, f: impl FnOnce(&mut Page, &[u8]) -> Vec<u8>) -> usize {
        self.output = f(&mut self.page, &std::mem::take(&mut self.input));
        self.output.len()
    }
}

#[no_mangle]
pub extern "C" fn input(length: usize) -> *mut u8 {
    SHARED.with_borrow_mut(|s| {
        s.input = vec![0; length];
        s.input.as_mut_ptr()
    })
}

#[no_mangle]
pub extern "C" fn open() -> usize {
    SHARED.with_borrow_mut(|s| s.answer(Page::open))
}

#[no_mangle]
pub extern "C" fn call() -> usize {
    SHARED.with_borrow_mut(|s| s.answer(Page::respond))
}

#[no_mangle]
pub extern "C" fn output() -> *const u8 {
    SHARED.with_borrow(|s| s.output.as_ptr())
}
