// And that `n` values are there, which don't change while they're lent.
use core::ffi::Ptr;

fn main() {
    let p: Ptr<u32> = Ptr::null();
    let _s = p.slice(4);
    // error: `slice` is unsafe, but it isn't in an `unsafe` block
}
