// C proves nothing of what it points to, so an export, which C calls,
// takes no reference: only scalars and addresses, which T reads only in
// `unsafe` code.
extern fn on_data(n: &u32) -> u32 { *n }
// error: an exported `extern fn` takes only integers, floats, `bool`s and `Ptr`s

fn main() {}
