// A kernel's first parameter is its thread's index, a `usize`.
#[kernel]
fn k(i: u32, o: &mut f32) with {} {
// error: a kernel's first parameter is its thread's index, a `usize`
    *o = i as f32;
}

fn main() {}
