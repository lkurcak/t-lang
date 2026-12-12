// A parameter's refinement can only name the parameters before it: of one
// after it, the message says so, not that there's no such value
// (t-aoc26's third day).
fn f(k: { v: i64 | v < n }, n: i64) -> i64 { k }

fn main() {}
// error: a parameter's refinement can only name the parameters before it, and `n` comes after `k`: put `n` first, or say this in `n`'s type
