// Nor behind a reference: the GPU's memory holds whatever bits it holds.
#[kernel]
fn k(i: usize, o: &mut usize, n: &{ n: usize | n > 0 }) with {} {
// error: a kernel takes no refinement
    *o = i / *n;
}

fn main() {}
