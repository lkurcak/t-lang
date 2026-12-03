// And that it's memory no value of T's is.
use core::ffi::Ptr;

fn main() {
    let p: Ptr<u32> = Ptr::null();
    p.write(1);
    // error: `write` is unsafe, but it isn't in an `unsafe` block
}
