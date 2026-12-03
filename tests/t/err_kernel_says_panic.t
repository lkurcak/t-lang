// Nor written ones.
#[kernel]
fn k(i: usize, o: &mut f32) with panic {
// error: a kernel has no effects, and `k` has `panic`
    *o = i as f32;
}

fn main() {}
