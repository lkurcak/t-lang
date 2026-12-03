// Code generic in a `T` with no bound gives back a `T` it was given (step
// 55's free theorems). Not with `T: Plain`: C can make one.
use core::mem::{Plain, size_of};

extern fn set<T: Plain>(dst: &mut T, b: u8, n: usize);

fn pick<T: Plain>(a: T, b: T) -> T {
    let _ = b;
    let mut x = a;
    // SAFETY: `set` writes the `n` bytes of the `T` it's lent.
    unsafe { set(&mut x, 0xff, size_of::<T>()) };
    x
}

fn main() {
    let r: usize = pick(1, 2);
    let b = [0u8; 4];
    let _ = b[r];
    // error: can't prove `i < self.len()` for argument `i` of `index`
}
