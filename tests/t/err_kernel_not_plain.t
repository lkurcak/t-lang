// A `bool` the launch passed could be a 2, as C's could.
#[kernel]
fn k(i: usize, o: &mut f32, on: &bool) with {} {
// error: after its index, a kernel takes `&mut T` and `&T`, its thread's own element of a buffer
    if *on {
        *o = i as f32;
    }
}

fn main() {}
