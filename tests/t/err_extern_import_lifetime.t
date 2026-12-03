extern fn get<'a>(x: &'a [u8]) -> i32;
// error: an imported `extern fn` has no lifetime parameters

fn main() {}
