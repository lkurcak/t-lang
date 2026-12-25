fn f(xs: &[u8]) -> usize {
    match xs {
        [a, a @ ..] => 1,
        _ => 0,
    }
}

fn main() {}
// error: `a` is bound more than once in the same pattern
