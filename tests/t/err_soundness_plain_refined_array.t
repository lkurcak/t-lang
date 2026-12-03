// An array of refined values, lent whole, as a `T` that's an array.
use core::mem::{Plain, size_of};

extern fn set<T: Plain>(dst: &mut T, b: u8, n: usize);

fn main() {
    let mut a: [{ v: usize | v < 4 }; 2] = [0, 1];
    // SAFETY: `set` writes the `n` bytes it's told, of what it's lent.
    unsafe { set(&mut a, 0xff, size_of::<[usize; 2]>()) };
    // error: can't prove `v < 4` of what `set` may write behind argument `dst`: `T: core::mem::Plain` can make or change a value of it
    let b = [0u8; 4];
    let _ = b[a[0]];
}
