// A `for` over a range, or over a stride, knows its item is below the
// iterator's end, which its equations make the `n` of `0..n`: so a bound
// of `n`, here from `n * n` being a length, bounds the item as it would
// after `if ii < n` (lemma P1 of docs/128-step-by.md).
use alloc::list::List;

/// `ii + 64` fits: `ii < n`, and `n * n` is a length, so `n` is at most
/// 2^32 on a 64-bit machine.
fn past(n: usize, _c: { c: &[f64] | c.len() == n * n }) -> usize with {} {
    let mut s = 0;
    for ii in 0..n {
        s = ii + 64;
    }
    s
}

const TILE: usize = 64;

fn min(a: usize, b: usize) -> { m: usize | m <= a && m <= b } with {} {
    if a < b { a } else { b }
}

/// `bench/float/matmul.t`'s tiles, three strides deep, each ending at the
/// lesser of a tile on and `n`.
fn tiles(
    n: usize,
    _a: { a: &[f64] | a.len() == n * n },
    _b: { b: &[f64] | b.len() == n * n },
    _c: { c: &[f64] | c.len() == n * n },
) -> usize with {} {
    let mut s = 0;
    for ii in (0..n).step_by(TILE) {
        let ie = min(ii + TILE, n);
        for kk in (0..n).step_by(TILE) {
            let ke = min(kk + TILE, n);
            for jj in (0..n).step_by(TILE) {
                let je = min(jj + TILE, n);
                s = je;
                let _ = (ie, ke);
            }
        }
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let m = List::filled(9, 0.0);
    if m.len() == 3 * 3 {
        out.line(&past(3, m.as_slice()))?;                              // expect: 66
        out.line(&tiles(3, m.as_slice(), m.as_slice(), m.as_slice()))?; // expect: 3
    }
    Ok(())
}
