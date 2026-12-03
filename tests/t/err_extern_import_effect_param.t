extern fn get<effect e>(x: &[u8]) -> i32;
// error: an imported `extern fn` has no effect parameter

fn main() {}
