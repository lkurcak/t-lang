// A `cast` changes what the address is said to be of, not what's there:
// reading a `u8` where a `u32` is breaks the obligation.
use core::ffi::Ptr;

fn main() {
    let x: u32 = 300;
    let p: Ptr<u8> = Ptr::to(&x).cast();
    // SAFETY: wrong: a `u32` is there.
    let _b = unsafe { p.read() };
    // error: unsafe code broke its obligation: `Ptr::read` of `u8`s, but it's an address of `u32`s
}
