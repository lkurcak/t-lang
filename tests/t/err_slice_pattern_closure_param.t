fn f(xs: &[u8]) -> u8 {
    let first = |[a, ..]: &[u8]| *a;
    first(xs)
}

fn main() {}
// error: refutable pattern in closure parameter: `[]` not covered; take a name, and `match` on it
