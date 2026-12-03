// An `extern fn` is C's, or called by C: not the GPU's.
#[kernel]
// error: `#[kernel]` can't be on an `extern fn`
extern fn k(i: usize, o: u32) -> u32 { o + i as u32 }

fn main() {}
