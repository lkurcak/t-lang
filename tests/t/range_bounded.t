// A range of `usize`s is an exact iterator: `len()` is what it has left,
// so `(a..b).enumerate()` can't panic, nor can `count`, and a count kept
// by hand in a `for` over one is bounded by it, as over a slice
// (docs/124-ranges-bounded.md).
/// What `a..b` has left after its first value at or past `m`, if one is.
fn after(a: usize, b: { b: usize | a <= b }, m: usize) -> usize with {} {
    for (k, x) in (a..b).enumerate() {
        if x >= m {
            // `k` is less than the `b - a` values it had.
            return b - a - k - 1;
        }
    }
    0
}

/// How many of `0..n` are even, in a `u8`: at most `n`, which fits.
fn evens(n: { n: usize | n <= 255 }) -> u8 with {} {
    let mut c: u8 = 0;
    for i in 0..n {
        if i % 2 == 0 {
            c += 1;
        }
    }
    c
}

/// Counts down from `n` as the range goes up.
fn down(a: usize, b: { b: usize | a <= b }) -> usize with {} {
    let mut left = b - a;
    for _i in a..b {
        left -= 1;
    }
    left
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    out.line(&after(3, 10, 5))?; // expect: 4
    out.line(&evens(9))?; // expect: 5
    out.line(&down(4, 9))?; // expect: 0
    let n: { n: usize | n == 7 } = (2..9).len();
    out.line(&n)?; // expect: 7
    out.line(&(5usize..5).count())?; // expect: 0
    out.line(&(1usize..4).rev().len())?; // expect: 3
    out.line(&(0..3).map(|x: usize| x * 2).len())?; // expect: 3
    let s = [1u8, 2, 3, 4];
    out.line(&(0usize..9).zip(s.iter()).len())?; // expect: 4
    // From both ends, it has what's between them.
    let mut r = 0..6;
    let _ = r.next();
    let _ = r.next_back();
    let k: { k: usize | k == 4 } = r.len();
    out.line(&k)?; // expect: 4
    Ok(())
}
