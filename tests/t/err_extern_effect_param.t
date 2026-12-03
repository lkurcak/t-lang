extern fn run<effect e>() with e {}
// error: an exported `extern fn` has no generic parameters

fn main() {}
