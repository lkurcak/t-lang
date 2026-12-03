// The same of refined arguments: what comes back needn't be one of them.
use core::mem::{Plain, size_of};

extern fn set<T: Plain>(dst: &mut T, b: u8, n: usize);

fn pick<T: Plain>(a: T, b: T) -> T {
    let _ = b;
    let mut x = a;
    // SAFETY: `set` writes the `n` bytes of the `T` it's lent.
    unsafe { set(&mut x, 0xff, size_of::<T>()) };
    x
}

fn small() -> { v: usize | v < 4 } { 1 }

fn main() {
    let r = pick(small(), small());
    let b = [0u8; 4];
    let _ = b[r];
    // error: can't prove `i < self.len()` for argument `i` of `index`
}
