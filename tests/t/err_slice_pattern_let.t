// A slice may have none.
fn f(xs: &[u8]) -> u8 {
    let [a, ..] = xs;
    *a
}

fn main() {}
// error: refutable pattern in `let`: `[]` not covered; use `match` instead
