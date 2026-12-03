// What `Ptr::to` gives is of a value of T's, which only a `&mut` changes:
// what T knows of it would be stale after a write through the address.
use core::ffi::Ptr;

fn main() {
    let x: u8 = 3;
    let p = Ptr::to(&x);
    // SAFETY: wrong: `x` is T's.
    unsafe { p.write(5) };
    // error: unsafe code broke its obligation: `Ptr::write` of an address `Ptr::to` or `to_first` gave
}
