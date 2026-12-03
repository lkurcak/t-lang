// And that a slice's last byte is its one 0.
use core::ffi::CStr;

fn main() {
    let _s = CStr::from_bytes_unchecked(b"ab");
    // error: `from_bytes_unchecked` is unsafe, but it isn't in an `unsafe` block
}
