// The same through safe code generic in a `Plain` type, which can have C
// make a value of it: its callers can't count on what's there being one
// they gave it.
use core::mem::Plain;

extern fn fill<T: Plain>(dst: &mut [T], b: u8, n: { n: usize | n <= dst.byte_len() });

fn spoil<T: Plain>(s: &mut [T]) {
    let n = s.byte_len();
    // SAFETY: `fill` writes the `n` bytes it's told, of what it's lent.
    unsafe { fill(s, 0xff, n) };
}

fn main() {
    let mut a: [{ v: usize | v < 4 }; 2] = [0, 1];
    spoil(a.as_mut_slice());
    // error: can't prove `v < 4` of what `spoil` may write behind argument `s`: `T: core::mem::Plain` can make or change a value of it
    let b = [0u8; 4];
    let _ = b[a[0]];
}
