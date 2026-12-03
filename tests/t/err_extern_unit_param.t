// `()` is a result C has, `void`, but no parameter.
extern fn f(x: ()) {}
// error: an exported `extern fn` takes only integers, floats, `bool`s and `Ptr`s: C lends nothing, as it proves nothing of what it points to, and a `()` is no C type

fn main() {}
