// Nor an array of them.
#[derive(Copy, Discard)]
struct Point { x: i32, y: i32 }

extern fn draw_two(ps: &[Point; 2]);
// error: an imported `extern fn` takes integers, floats, `bool`s, `Ptr`s and `CStr`s, and references to them, to arrays of them and to slices of them, which C is lent for the call, not `&[Point; 2]`

fn main() {}
