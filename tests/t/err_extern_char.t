// A `char` is a `u32` that's a scalar value, which C doesn't promise.
extern fn f(c: char) {}
// error: an exported `extern fn` takes only integers, floats, `bool`s and `Ptr`s: C lends nothing, as it proves nothing of what it points to, and a `char` is no C type

fn main() {}
