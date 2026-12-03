// An address doesn't keep what it's of alive: reading it after it's gone
// breaks the obligation.
use alloc::boxed::Box;
use core::ffi::Ptr;

fn main() with alloc {
    let p = {
        let b = Box::new(5u32);
        Ptr::to(&*b)
    };
    // SAFETY: wrong: the box is gone.
    let _x = unsafe { p.read() };
    // error: unsafe code broke its obligation: `Ptr::read` of an address of a value that's gone
}
