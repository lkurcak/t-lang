// A slice of one that isn't `[1]` gets to the last arm.
fn f(xs: &[u8]) -> u8 with {} {
    match xs {
        [1] => 1,
        [] => 0,
        _ => xs[1],
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
