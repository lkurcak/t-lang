// A struct's layout is T's own, which C can't read or write: a reference
// to one isn't lent to C.
struct Point { x: i32, y: i32 }

extern fn draw(p: &Point);
// error: an imported `extern fn` takes integers, floats, `bool`s, `Ptr`s and `CStr`s, and references to them, to arrays of them and to slices of them, which C is lent for the call, not `&Point`

fn main() {}
