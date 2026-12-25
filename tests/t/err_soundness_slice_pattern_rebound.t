// What the pattern says is of the slice it matched, not of the next one the
// variable has.
fn f(xs: &[u8], ys: &[u8]) -> u8 with {} {
    let mut s = xs;
    if let [_, rest @ ..] = s {
        s = ys;
        if rest.len() > 0 { s[1] } else { 0 }
    } else {
        0
    }
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
