// And that nothing else uses them while they're lent to change.
use core::ffi::Ptr;

fn main() {
    let p: Ptr<u32> = Ptr::null();
    let _s = p.slice_mut(4);
    // error: `slice_mut` is unsafe, but it isn't in an `unsafe` block
}
