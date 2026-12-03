// It says one thing.
#[kernel(x)]
// error: `#[kernel]` takes nothing
fn k(i: usize, o: &mut f32) with {} {
    *o = i as f32;
}

fn main() {}
