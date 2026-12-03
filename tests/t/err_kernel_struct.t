// T promises nothing of how a struct is laid out, so a launch can't pass one.
#[derive(Copy, Discard)]
struct P { x: f32, y: f32 }

#[kernel]
fn k(i: usize, o: &mut f32, p: P) with {} {
// error: a kernel takes `&mut T` and `&T`, its thread's own element of a buffer, `&[T]`, a whole buffer, and `T`, the same for every thread, each `T` an integer, a float or an array of them, not `P`
    *o = p.x + p.y + i as f32;
}

fn main() {}
