// `x` would be bound from the slice the guard put there, which may be empty
// (lemma G2 of docs/129-guards.md).
fn f<'a>(xs: &'a [u8], ys: &'a [u8]) -> u8 with {} {
    let mut s = xs;
    match s {
        [x, ..] if {
            s = ys;
            true
        } => *x,
        _ => 0,
    }
}

fn main() {}
// error: cannot assign to `s` while `s` is borrowed
