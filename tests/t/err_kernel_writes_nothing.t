// A kernel writes its thread's own element of a buffer: that's all it
// does, and how many there are says how many threads run.
#[kernel]
fn k(i: usize, a: &f32, b: &[f32]) with {} {
// error: a kernel takes its thread's own element of a buffer to write, an `&mut T`
    let _ = (i, a, b);
}

fn main() {}
