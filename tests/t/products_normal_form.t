// Products of equal factors are equal, however long the chain of
// equalities that says so, and a product whose factor is itself a product
// is the product of all three (docs/109-what-a-lend-keeps.md).
fn need(n: usize, m: { m: usize | m == n }) with {} {
    let _ = (n, m);
}

/// `z`'s shape is `c` by `p`, by way of `zr` and `zc`.
fn chain(
    c: usize,
    p: usize,
    zr: { r: usize | r == c },
    zc: { k: usize | k == p },
    r2: { r: usize | r == zr },
    k2: { k: usize | k == zc },
    len: { l: usize | l == r2 * k2 },
) with {} {
    need(c * p, len);
}

/// `rows` is `n * p`, and `pc` is `p * c`: `rows * c` is `n * pc`.
fn three(
    n: usize,
    p: usize,
    c: usize,
    rows: { r: usize | r == n * p },
    pc: { q: usize | q == p * c },
    len: { l: usize | l == rows * c },
) with {} {
    need(n * pc, len);
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    chain(2, 3, 2, 3, 2, 3, 6);
    three(2, 3, 4, 6, 12, 24);
    out.line(&"ok")?; // expect: ok
    Ok(())
}
