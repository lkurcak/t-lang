// Nor in a buffer's values.
#[kernel]
fn k(i: usize, o: &mut f32, a: &[[{ v: u8 | v < 4 }; 2]]) with {} {
// error: a kernel takes no refinement
    let _ = (i, a);
    *o = 0.0;
}

fn main() {}
