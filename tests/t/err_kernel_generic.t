// The GPU calls a kernel by its name, as it is.
use core::mem::Plain;

#[kernel]
fn k<T: Plain>(i: usize, o: &mut T, a: &T) with {} {
// error: a kernel has no type parameters
    let _ = i;
    *o = *a;
}

fn main() {}
