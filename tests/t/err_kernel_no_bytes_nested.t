// Three arrays of none take no bytes either.
#[kernel]
fn none(_: usize, o: &mut u8, a: &[[[u16; 0]; 3]]) with {} {
// error: a kernel's `[[u16; 0]; 3]` takes no bytes, being an array of none
    *o = 0;
    let _ = a;
}

fn main() {}
