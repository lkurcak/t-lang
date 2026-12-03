// C's `char` may be signed, but a `CStr`'s bytes are `u8`s: an address of
// `i8`s isn't one of bytes, even with a 0 among them.
use core::ffi::{CStr, Ptr};

fn main() {
    let xs = [97i8, 0];
    let p: Ptr<u8> = Ptr::to_first(xs.as_slice()).cast();
    // SAFETY: wrong: they're `i8`s.
    let _s = unsafe { CStr::from_ptr(p) };
    // error: unsafe code broke its obligation: `CStr::from_ptr` of `u8`s, but it's an address of `i8`s
}
