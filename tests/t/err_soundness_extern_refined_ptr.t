// Nor of what a `Ptr` points to: `read` would give what C wrote, as the
// refined type, unchecked.
use core::ffi::Ptr;

extern fn take(p: Ptr<{ x: u8 | x < 5 }>);
// error: an `extern fn` takes no refinement behind a reference or an address

fn main() {}
