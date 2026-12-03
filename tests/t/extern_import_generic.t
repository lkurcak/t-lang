// An import generic in `Plain` types (docs/113-plain.md): a bound that
// implies `Plain`, a `where` clause, its values behind references, in
// arrays and slices, and in `Ptr`s. Never called here, as the interpreter
// can't call C.
use core::ffi::Ptr;
use core::mem::{Plain, size_of};

/// Plain data of four bytes or more.
trait Wide: Plain {}

impl Wide for u32 {}

extern fn put<T: Wide>(src: &[T], n: { n: usize | n <= src.byte_len() }) -> i32;
extern fn get<T>(dst: &mut [T], n: { n: usize | n <= dst.byte_len() }) -> i32 where T: Plain;
extern fn rows<T: Plain>(at: Ptr<T>, out: &mut Ptr<T>, pairs: &[[T; 2]]) -> Ptr<T>;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let xs = [1u32, 2, 3];
    let s = xs.as_slice();
    out.line(&s.byte_len())?; // expect: 12
    if size_of::<u8>() == 2 {
        let mut ys = [0.0f64; 2];
        let d = ys.as_mut_slice();
        let n = d.byte_len();
        let mut p = Ptr::null();
        // SAFETY: never run.
        unsafe {
            let _ = put(s, s.byte_len());
            let _ = get(d, n);
            let _ = rows(Ptr::to_first(s), &mut p, [[1u32, 2]].as_slice());
        }
    }
    Ok(())
}
