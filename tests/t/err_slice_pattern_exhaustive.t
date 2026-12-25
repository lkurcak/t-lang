// No arm is for a slice longer than two.
fn f(xs: &[u8]) -> u8 {
    match xs {
        [] => 0,
        [a] => *a,
        [a, b] => *a ^ *b,
    }
}

fn main() {}
// error: non-exhaustive `match`: `[_, _, _, ..]` not covered
