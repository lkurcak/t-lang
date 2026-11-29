//! `n` by `n` matrices multiplied, row by row in a list each: naively,
//! a dot product of a row and a column for each element, or in tiles of
//! 64 by 64 so what's read stays in the cache. Each element is the same
//! sum, in the same order, either way.

use alloc::list::List;

/// The element in row `i`, column `j` of `m`, `n` by `n`, row by row.
fn at(
    n: usize,
    m: { m: &[f64] | m.len() == n * n },
    i: { i: usize | i < n },
    j: { j: usize | j < n },
) -> f64 with {} {
    m[i * n + j]
}

/// Adds `v` to the element in row `i`, column `j` of `m`.
fn add(
    n: usize,
    m: { m: &mut [f64] | m.len() == n * n },
    i: { i: usize | i < n },
    j: { j: usize | j < n },
    v: f64,
) with {} {
    let p = i * n + j;
    m[p] = m[p] + v;
}

/// `c`, all zeros, is `a` times `b`: each element a row of `a` times a
/// column of `b`.
fn naive(
    n: usize,
    a: { a: &[f64] | a.len() == n * n },
    b: { b: &[f64] | b.len() == n * n },
    c: { c: &mut [f64] | c.len() == n * n },
) with {} {
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for k in 0..n {
                s = s + at(n, a, i, k) * at(n, b, k, j);
            }
            add(n, c, i, j, s);
        }
    }
}

const TILE: usize = 64;

/// The lesser of `a` and `b`.
fn min(a: usize, b: usize) -> { m: usize | m <= a && m <= b } with {} { if a < b { a } else { b } }

/// `c` is `a` times `b`, a tile at a time: `c` is all zeros, and gets each
/// `a[i][k] * b[k][j]` added in turn, `k` from 0 up.
fn tiled(
    n: usize,
    a: { a: &[f64] | a.len() == n * n },
    b: { b: &[f64] | b.len() == n * n },
    c: { c: &mut [f64] | c.len() == n * n },
) with {} {
    let mut ii = 0;
    while ii < n {
        let ie = min(ii + TILE, n);
        let mut kk = 0;
        while kk < n {
            let ke = min(kk + TILE, n);
            let mut jj = 0;
            while jj < n {
                let je = min(jj + TILE, n);
                for i in ii..ie {
                    for k in kk..ke {
                        let aik = at(n, a, i, k);
                        for j in jj..je {
                            add(n, c, i, j, aik * at(n, b, k, j));
                        }
                    }
                }
                jj = je;
            }
            kk = ke;
        }
        ii = ie;
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let n = match os.args.get(0) {
        Some(s) => s.parse::<usize>().unwrap_or(64),
        None => 64,
    };
    let tile = match os.args.get(1) {
        Some(s) => s == "tiled",
        None => false,
    };
    let mut a = List::filled(n * n, 0.0);
    let mut b = List::filled(n * n, 0.0);
    let mut c = List::filled(n * n, 0.0);
    for i in 0..n * n {
        a[i] = ((i % 7) as f64) * 0.25;
        b[i] = ((i % 5) as f64) * 0.5;
    }
    if tile {
        tiled(n, a.as_slice(), b.as_slice(), c.as_mut_slice());
    } else {
        naive(n, a.as_slice(), b.as_slice(), c.as_mut_slice());
    }
    let mut sum = 0.0;
    for i in 0..n * n {
        sum = sum + c[i];
    }
    out.line(&sum)?;
    Ok(())
}
