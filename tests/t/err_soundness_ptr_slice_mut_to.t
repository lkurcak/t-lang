// Nor lent to change, through the address.
use core::ffi::Ptr;

fn main() {
    let xs = [1u8, 2];
    let p = Ptr::to_first(xs.as_slice());
    // SAFETY: wrong: `xs` is T's.
    let s = unsafe { p.slice_mut(2) };
    // error: unsafe code broke its obligation: `Ptr::slice_mut` of an address `Ptr::to` or `to_first` gave
    s[0] = 9;
}
