// C proves nothing of what it writes: an import promises nothing with
// `ensures`.
extern fn bump(n: &mut u32) ensures *n == old(*n) + 1;
// error: an `extern fn` promises nothing with `ensures`

fn main() {}
