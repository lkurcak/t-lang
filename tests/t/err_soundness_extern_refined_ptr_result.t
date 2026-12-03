// Nor what one C gives back points to.
use core::ffi::Ptr;

extern fn give() -> Ptr<{ x: u8 | x < 5 }>;
// error: an `extern fn` gives back no refinement behind an address

fn main() {}
