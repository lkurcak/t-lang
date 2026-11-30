//! A dot product of two vectors of `n` floats, `reps` times, one element
//! changed between each: a sum in order, or, given `lanes`, in the order
//! T's `Float::dot` says. The same algorithm as `dot.t`.

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut s = 0.0;
    for i in 0..a.len() {
        s = s + a[i] * b[i];
    }
    s
}

/// The sum of the products in T's order: 8 lanes, lane `k` adding the
/// products at `k`, `k + 8` and so on from `-0.0`, joined by halves, in
/// blocks of 1024; a longer slice cut after the greatest block times a
/// power of two below its length.
fn dot_lanes(a: &[f64], b: &[f64]) -> f64 {
    const BLOCK: usize = 1024;
    let n = a.len();
    if n > BLOCK {
        let mut m = BLOCK;
        while n - m > m {
            m += m;
        }
        return dot_lanes(&a[..m], &b[..m]) + dot_lanes(&a[m..], &b[m..]);
    }
    let mut s = [-0.0f64; 8];
    for (p, q) in a.chunks_exact(8).zip(b.chunks_exact(8)) {
        for k in 0..8 {
            s[k] = s[k] + p[k] * q[k];
        }
    }
    let r = n - n % 8;
    for k in 0..n % 8 {
        s[k] = s[k] + a[r + k] * b[r + k];
    }
    for k in 0..4 {
        s[k] = s[k] + s[k + 4];
    }
    for k in 0..2 {
        s[k] = s[k] + s[k + 2];
    }
    s[0] + s[1]
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1000);
    let reps = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(100);
    let lanes = args.next().is_some_and(|s| s == "lanes");
    let mut a = vec![0.0; n];
    let mut b = vec![0.0; n];
    for i in 0..n {
        a[i] = 1.0 / (i + 1) as f64;
        b[i] = ((i % 5) as f64) * 0.5 - 1.0;
    }
    let mut total = 0.0;
    for r in 0..reps {
        if n > 0 {
            let i = r % n;
            b[i] = b[i] + 1.0;
        }
        total = total + if lanes { dot_lanes(&a, &b) } else { dot(&a, &b) };
    }
    println!("{total:?}");
}
