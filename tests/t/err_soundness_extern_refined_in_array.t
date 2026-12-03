// Nor of an array's.
extern fn fill(xs: &mut [{ x: u8 | x < 5 }; 4]);
// error: an `extern fn` takes no refinement behind a reference or an address

fn main() {}
