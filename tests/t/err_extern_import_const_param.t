extern fn get<const N: usize>(x: &[u8; N]) -> i32;
// error: an imported `extern fn` has no const parameter

fn main() {}
