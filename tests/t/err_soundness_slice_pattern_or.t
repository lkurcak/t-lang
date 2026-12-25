// It may be the second that matched.
fn f(xs: &[u8]) -> u8 with {} {
    match xs {
        [_, _] | [1, ..] => xs[1],
        _ => 0,
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
