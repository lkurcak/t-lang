// A `CStr`'s bytes end in a 0 because only core makes one: its field is
// private.
use core::ffi::CStr;

fn main() {
    let _s = CStr { bytes: b"ab" };
    // error: field `bytes` of `CStr` is private to `core::ffi`
}
