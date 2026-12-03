// An export's `Ptr` too: C proves nothing of what's there.
use core::ffi::Ptr;

extern fn on_value(p: Ptr<{ x: u8 | x < 5 }>) {}
// error: an `extern fn` takes no refinement behind a reference or an address

fn main() {}
