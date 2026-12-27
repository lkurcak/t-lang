// Nothing is known of what a division by 0 gives, whatever `a / 2` is.
fn f(a: u64, b: u64) -> { r: u64 | r == a / 2 } { b / 0 }

fn main() {}
// error: can't prove `r == a / 2` for the result of `f`
