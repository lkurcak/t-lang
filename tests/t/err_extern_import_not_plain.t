// C reads and writes what it's lent as bytes: a `T` with no bound could
// be a `bool`, or a reference.
extern fn put<T>(src: &[T], n: usize) -> i32;
// error: a type parameter of an imported `extern fn` must be `Plain`

fn main() {}
