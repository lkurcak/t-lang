// An arm whose guard failed says nothing of its slice's length.
fn f(xs: &[u8], k: bool) -> u8 with {} {
    match xs {
        [] if k => 0,
        _ => xs[0],
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
