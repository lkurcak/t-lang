// Nothing is at the null address.
use core::ffi::Ptr;

fn main() {
    let p: Ptr<u32> = Ptr::null();
    // SAFETY: wrong: it's null.
    let _x = unsafe { p.read() };
    // error: unsafe code broke its obligation: `Ptr::read` of a null address
}
