// `(a..b).step_by(s)` (step 128): from `a`, `s` apart, before `b`. A loop
// over one knows `a <= x` and `x < b`, as over `a..b`, and of `usize`s
// it's bounded, so `enumerate` and `count` can't panic and a count kept by
// hand is bounded by what's from `a` to `b` (docs/128-step-by.md).
use core::num::{greatest, least};

/// Whether every `period`th byte from each start agrees, where it's known:
/// t-aoc26's fourth day, which was a `while` with its addition guarded.
fn agrees(bytes: &[u8], period: { p: usize | p > 0 }) -> bool with {} {
    for start in 0..period {
        let mut color = b'?';
        for i in (start..bytes.len()).step_by(period) {
            let now = bytes[i];
            if now != b'?' {
                if color != b'?' && color != now {
                    return false;
                }
                color = now;
            }
        }
    }
    true
}

/// Where a tile from `i` ends: `TILE` on, or `n`, without adding past it.
fn tile_end(i: usize, n: { n: usize | i < n }) -> { e: usize | i < e && e <= n } with {} {
    if n - i > 4 { i + 4 } else { n }
}

/// The element in row `i`, column `j` of `m`, `n` by `n`, row by row.
fn at(
    n: usize,
    m: { m: &[u64] | m.len() == n * n },
    i: { i: usize | i < n },
    j: { j: usize | j < n },
) -> u64 with {} { m[i * n + j] }

/// The sum of a `n` by `n` matrix, a tile at a time.
fn tiled(n: usize, m: { m: &[u64] | m.len() == n * n }) -> u64 with panic {
    let mut s = 0;
    for ii in (0..n).step_by(4) {
        for jj in (0..n).step_by(4) {
            for i in ii..tile_end(ii, n) {
                for j in jj..tile_end(jj, n) {
                    s = s + at(n, m, i, j);
                }
            }
        }
    }
    s
}

/// How many of `0..n` it gives by threes, counted in a `u8`: at most `n`,
/// which fits.
fn thirds(n: { n: usize | n <= 255 }) -> u8 with {} {
    let mut c: u8 = 0;
    for _i in (0..n).step_by(3) {
        c += 1;
    }
    c
}

/// Each value's index can't pass the greatest `usize`, nor be more than
/// what's from `a` to `b`, and each value is at least `a`.
fn indexed(a: usize, b: { b: usize | a <= b }) -> (usize, usize) with {} {
    let mut last = (0, 0);
    for (k, x) in (a..b).step_by(7).enumerate() {
        last = (b - a - k, x - a);
    }
    last
}

/// Every value it gives, a space apart.
fn values<T: Int + core::fmt::Display>(it: core::ops::StepBy<T>) -> alloc::string::String
with alloc
{ it.collect::<alloc::list::List<T>>().join(" ") }

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    out.line(&agrees(b"ab?ab", 2))?;   // expect: false
    out.line(&agrees(b"ab?ab?a", 3))?; // expect: true
    let m: alloc::list::List<u64> = (0u64..49).collect();
    if m.len() == 7 * 7 {
        out.line(&tiled(7, m.as_slice()))?; // expect: 1176
    }
    out.line(&thirds(10))?; // expect: 4
    let (left, last) = indexed(3, 40);
    out.line(&left)?;                            // expect: 32
    out.line(&last)?;                            // expect: 35
    out.line(&(0usize..11).step_by(5).count())?; // expect: 3
    out.line(&values((0usize..10).step_by(4)))?; // expect: 0 4 8
    // A step past the end gives the start alone, and an empty range none.
    out.line(&values((3u32..10).step_by(100)))?;         // expect: 3
    out.line(&values((5i16..5).step_by(1)).is_empty())?; // expect: true
    out.line(&values((9i32..2).step_by(2)).is_empty())?; // expect: true
    // warning: this range is empty: `9` is after `2`, so it never yields anything
    // Near the greatest value of its type, it stops where adding would
    // overflow; near the least, it starts there.
    out.line(&values((250u8..255).step_by(3)))?;           // expect: 250 253
    out.line(&values((250u8..255).step_by(255)))?;         // expect: 250
    out.line(&values((least::<i8>()..127).step_by(100)))?; // expect: -128 -28 72
    out.line(&values((120i8..127).step_by(127)))?;         // expect: 120
    let g = greatest::<usize>();
    out.line(&(g - 5..g).step_by(2).count())?; // expect: 3
    out.line(&values((least::<i64>()..least::<i64>() + 3).step_by(2)))?; // expect: -9223372036854775808 -9223372036854775806
    // What it says of itself.
    let s = (2u16..9).step_by(3);
    let a: { a: u16 | a == 2 } = s.start();
    let b: { b: u16 | b == 9 } = s.end();
    let c: { c: u16 | c == 3 } = s.step();
    out.line(&(a + b + c))?; // expect: 14
    Ok(())
}
