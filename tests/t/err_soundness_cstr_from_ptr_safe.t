// That a 0 ends the bytes at an address is the caller's to know.
use core::ffi::{CStr, Ptr};

fn main() {
    let p: Ptr<u8> = Ptr::null();
    let _s = CStr::from_ptr(p);
    // error: `from_ptr` is unsafe, but it isn't in an `unsafe` block
}
