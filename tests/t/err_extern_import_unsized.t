extern fn get<unsized D>(x: &D) -> i32;
// error: an imported `extern fn` has no `unsized` parameter

fn main() {}
