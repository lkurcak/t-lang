// A slice longer than what's there.
use core::ffi::Ptr;

fn main() {
    let xs = [1u8, 2, 3];
    let p = Ptr::to_first(xs.as_slice());
    // SAFETY: wrong: there are three.
    let _s = unsafe { p.slice(4) };
    // error: unsafe code broke its obligation: `Ptr::slice` of 4, but only 3 are there
}
