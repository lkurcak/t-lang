// A `CStr` C passes would be a promise that its bytes end in a 0, which C
// keeps without T checking it: an export takes a `Ptr<u8>` instead.
use core::ffi::CStr;

extern fn on_name(name: CStr) {}
// error: an exported `extern fn` takes only integers, floats, `bool`s and `Ptr`s

fn main() {}
