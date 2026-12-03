// A refined field, lent: proved again after the call, of what C may have
// left there, which is anything.
use core::mem::{Plain, size_of};

extern fn set<T: Plain>(dst: &mut T, b: u8, n: usize);

#[derive(Copy, Discard)]
struct S { k: { k: usize | k < 4 } }

fn main() {
    let mut s = S { k: 1 };
    // SAFETY: `set` writes the `n` bytes it's told, of what it's lent.
    unsafe { set(&mut s.k, 0xff, size_of::<usize>()) };
    // error: can't prove `k < 4` for field `k` of `S`
    let b = [0u8; 4];
    let _ = b[s.k];
}
