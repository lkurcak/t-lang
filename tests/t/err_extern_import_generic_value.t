use core::mem::Plain;

// A `T` by value is passed as C passes an `f32` or a `u8`, which differ:
// one C function can't take both.
extern fn put<T: Plain>(x: T) -> i32;
// error: an imported `extern fn` takes its type parameters' values only behind a reference, where C sees a `void *` at every type, not `T`

fn main() {}
