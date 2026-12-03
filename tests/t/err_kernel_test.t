// A kernel isn't a test as well.
#[test]
#[kernel]
// error: a kernel can't be `#[test]` as well
fn k(i: usize, o: &mut f32) with {} {
    *o = i as f32;
}

fn main() {}
