// What launches a kernel proves nothing of its index either.
#[kernel]
fn k(i: { i: usize | i < 4 }, o: &mut f32, a: &[f32; 4]) with {} {
// error: a kernel's first parameter is its thread's index, a `usize`, of which nothing is known
    *o = a[i];
}

fn main() {}
