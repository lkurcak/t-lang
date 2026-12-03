// A kernel takes its index first, before anything else.
#[kernel]
fn k() with {} {}
// error: a kernel's first parameter is its thread's index

fn main() {}
