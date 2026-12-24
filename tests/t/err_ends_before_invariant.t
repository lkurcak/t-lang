fn f(n: u64) with {} { let mut i = n; while i > 0 ends by i invariant i <= n { i -= 1; } }
fn main() {}
// error: a loop's `ends by` comes after its `invariant`s
