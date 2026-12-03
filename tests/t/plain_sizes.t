// `size_of` and `byte_len` (docs/113-plain.md): how many bytes C lays a
// `Plain` type's values out in, which the interpreter says too, and checks
// in refinements.
use core::mem::{Plain, size_of};

/// The bytes of `n` of `s`'s, which are at most all of them.
fn first_bytes<T: Plain>(s: &[T], n: { n: usize | n <= s.byte_len() }) -> usize { n }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&size_of::<i8>())?; // expect: 1
    out.line(&size_of::<u16>())?; // expect: 2
    out.line(&size_of::<f32>())?; // expect: 4
    out.line(&size_of::<i64>())?; // expect: 8
    out.line(&size_of::<isize>())?; // expect: 8
    out.line(&size_of::<[u8; 0]>())?; // expect: 0
    out.line(&size_of::<[[u16; 3]; 2]>())?; // expect: 12
    let xs = [1.0f64, 2.0, 3.0];
    let s = xs.as_slice();
    out.line(&s.byte_len())?; // expect: 24
    out.line(&first_bytes(s, s.byte_len()))?; // expect: 24
    let pairs = [[1u8, 2], [3, 4]];
    let p = pairs.as_slice();
    // What the checker doesn't know of `byte_len`, the interpreter checks.
    if p.byte_len() >= 3 {
        out.line(&first_bytes(p, 3))?; // expect: 3
    }
    let none: [[f32; 0]; 3] = [[], [], []];
    out.line(&none.as_slice().byte_len())?; // expect: 0
    Ok(())
}
