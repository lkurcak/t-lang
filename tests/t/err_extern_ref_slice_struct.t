// Nor a slice of them.
#[derive(Copy, Discard)]
struct Point { x: i32, y: i32 }

extern fn draw_all(ps: &[Point], n: usize);
// error: an imported `extern fn` takes integers, floats, `bool`s, `Ptr`s and `CStr`s, and references to them, to arrays of them and to slices of them, which C is lent for the call, not `&[Point]`

fn main() {}
