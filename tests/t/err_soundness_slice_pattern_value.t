// Not matching `[1, ..]` says nothing of the length: it may start with 2.
// `[]` gets there too.
fn f(xs: &[u8]) -> u8 with {} {
    match xs {
        [1, ..] => 1,
        _ => xs[0],
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
