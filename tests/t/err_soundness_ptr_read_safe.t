// That there's a `T` at an address is the caller's to know.
use core::ffi::Ptr;

fn main() {
    let p: Ptr<u32> = Ptr::null();
    let _x = p.read();
    // error: `read` is unsafe, but it isn't in an `unsafe` block
}
