// `rest` is all but one of `xs`, so its length and one is one too many.
fn f(xs: &[u8]) -> u8 with {} {
    match xs {
        [_, rest @ ..] => xs[rest.len() + 1],
        [] => 0,
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
