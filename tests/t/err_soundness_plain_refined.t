// C writes bytes, any bytes: what it's lent of a refined type would break
// the refinement the checker goes on believing.
use core::mem::Plain;

extern fn fill<T: Plain>(dst: &mut [T], b: u8, n: { n: usize | n <= dst.byte_len() });

fn main() {
    let mut a: [{ v: usize | v < 4 }; 2] = [0, 1];
    let s = a.as_mut_slice();
    let n = s.byte_len();
    // SAFETY: `fill` writes the `n` bytes it's told, of what it's lent.
    unsafe { fill(s, 0xff, n) };
    // error: can't prove `v < 4` of what `fill` may write behind argument `dst`: `T: core::mem::Plain` can make or change a value of it
    let b = [0u8; 4];
    let _ = b[a[0]];
}
