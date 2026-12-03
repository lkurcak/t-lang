use core::mem::Plain;

// What C writes needn't be equal to itself: a NaN isn't.
extern fn get<T: Plain>(x: &mut [{ v: T | v == v }]) -> i32;
// error: an `extern fn` takes no refinement behind a reference or an address

fn main() {}
