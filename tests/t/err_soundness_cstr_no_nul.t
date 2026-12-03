// `from_ptr` reads up to a 0, which must be in what's there.
use core::ffi::{CStr, Ptr};

fn main() {
    let xs = [b'a', b'b'];
    // SAFETY: wrong: there's no 0.
    let _s = unsafe { CStr::from_ptr(Ptr::to_first(xs.as_slice())) };
    // error: unsafe code broke its obligation: `CStr::from_ptr`, but there's no 0 in the 2 bytes it points to
}
