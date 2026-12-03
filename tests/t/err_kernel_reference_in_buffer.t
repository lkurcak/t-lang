// An address in a buffer would be one the launch made up.
#[kernel]
fn k(i: usize, o: &mut f32, a: &[&f32]) with {} {
// error: not `&[&f32]`
    if i < a.len() {
        *o = *a[i];
    }
}

fn main() {}
