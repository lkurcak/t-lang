// What a kernel does is what it writes.
#[kernel]
fn k(i: usize, o: &mut f32) -> f32 with {} {
// error: a kernel gives back nothing
    *o = 1.0;
    i as f32
}

fn main() {}
