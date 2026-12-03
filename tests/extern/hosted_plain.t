// Plain memory lent to C (docs/113-plain.md), with the C file beside it:
// imports generic in a `Plain` type, which C sees as bytes, at several
// types; `size_of` and `byte_len`, as C's `sizeof` says.
use core::mem::{Plain, size_of};

extern fn plain_put<T: Plain>(src: &[T], n: { n: usize | n <= src.byte_len() }) -> i32;
extern fn plain_get<T: Plain>(dst: &mut [T], n: { n: usize | n <= dst.byte_len() }) -> i32;
extern fn plain_set<T: Plain>(dst: &mut T, b: u8, n: usize);

/// What C put in the store, as `T`s: as many as `out` has.
fn get<T: Plain>(out: &mut [T]) -> i32 {
    let n = out.byte_len();
    // SAFETY: `plain_get` writes `n` bytes of `out`, and nothing else.
    unsafe { plain_get(out, n) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&size_of::<u8>())?; // prints: 1
    out.line(&size_of::<f64>())?; // prints: 8
    out.line(&size_of::<usize>())?; // prints: 8
    out.line(&size_of::<[i16; 3]>())?; // prints: 6
    out.line(&size_of::<[[f32; 4]; 2]>())?; // prints: 32
    let xs = [1.5f32, -2.0, 0.25, 8.0];
    let lent = xs.as_slice();
    out.line(&lent.byte_len())?; // prints: 16
    // SAFETY: `plain_put` reads the bytes it's told, of what it's lent.
    let _ = unsafe { plain_put(lent, lent.byte_len()) };
    // The same bytes, back as `f32`s, then as `u32`s: their bits.
    let mut ys = [0.0f32; 4];
    let _ = get(ys.as_mut_slice());
    out.line(&ys[1])?; // prints: -2.0
    let mut bits = [0u32; 4];
    let _ = get(bits.as_mut_slice());
    out.line(&bits[0])?; // prints: 1069547520
    // Two `[f32; 2]`s, the four in a row.
    let mut pairs = [[0.0f32; 2]; 2];
    let _ = get(pairs.as_mut_slice());
    out.line(&pairs[1][1])?; // prints: 8.0
    // One `u64`, of eight bytes C set.
    let mut word = 0u64;
    // SAFETY: `plain_set` writes the `n` bytes of the `u64` it's lent.
    unsafe { plain_set(&mut word, 0xab, size_of::<u64>()) };
    out.line(&word)?; // prints: 12370169555311111083
    let empty: [u16; 0] = [];
    out.line(&empty.as_slice().byte_len())?; // prints: 0
    Ok(())
}
