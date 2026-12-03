// The GPU has nothing to stop for a panic: a kernel has no effects.
#[kernel]
fn k(i: usize, o: &mut u32) {
// error: a kernel has no effects, and `k` has `panic`
    *o = i as u32;
}

fn main() {}
