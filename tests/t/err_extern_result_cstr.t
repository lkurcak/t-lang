// Nor a C string: C's is a `Ptr<u8>`, which `CStr::from_ptr` lends, in
// `unsafe` code.
use core::ffi::CStr;

extern fn name() -> CStr<'static>;
// error: an `extern fn` gives back an integer, a float, a `bool`, a `Ptr`, `()` or `!`, which are what C's can, not `CStr<'static>`

fn main() {}
