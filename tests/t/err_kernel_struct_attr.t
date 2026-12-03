// Only a function is run.
#[kernel]
// error: `#[kernel]` can only be on a function of a module
struct S {}

fn main() {}
