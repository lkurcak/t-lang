use core::mem::Plain;

extern fn get<T: Plain>(x: &T) -> T;
// error: an `extern fn` gives back an integer, a float, a `bool`, a `Ptr`, `()` or `!`, which are what C's can, not `T`

fn main() {}
