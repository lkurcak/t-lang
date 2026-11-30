// Products are equal only where their factors are: `pd` is `p * d`, and
// nothing says `d` is `c`.
fn need(n: usize, m: { m: usize | m == n }) with {} {
    let _ = (n, m);
}

fn three(
    n: usize,
    p: usize,
    c: usize,
    d: usize,
    rows: { r: usize | r == n * p },
    pd: { q: usize | q == p * d },
    len: { l: usize | l == rows * c },
) with panic {
    need(n * pd, len);
}

fn main() with panic {
    three(1, 1, 2, 3, 1, 3, 2);
}
// error: can't prove `m == n` for argument `m` of `need`
