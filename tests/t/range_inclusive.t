// `a..=b` (step 118): from `a` to `b`, both included, to the greatest
// value of its type too, and what a loop over one knows: `a <= x` and
// `x <= b`, through adapters and from either end.
use core::num::{greatest, least};

fn need(_x: { x: u8 | x >= 3 && x <= 9 }) {}

// No `n + 1` to prove, where `0..n + 1` would need it.
fn sum(a: &[u64], n: usize) -> u64 with panic {
    let mut s = 0;
    if n < a.len() {
        for i in 0..=n {
            s = s + a[i];
        }
    }
    s
}

// Neither difference can overflow.
fn spread(a: u32, b: u32) -> u32 with {} {
    let mut m = 0;
    for x in a..=b {
        m = x - a + (b - x);
    }
    m
}

// A count kept by hand: what it's counted and what's left, `it.end() -
// it.start() + 1`, are never more than there were, as `next` takes one
// end or the other in by one.
fn ones(a: &[u8; 64]) -> { m: u8 | m <= 64 } with {} {
    let mut m: u8 = 0;
    for s in it: 0..=63u8 invariant m + it.end() <= it.start() + 63 && it.start() <= it.end() + 1 {
        if a[s as usize] == 1 {
            m = m + 1;
        }
    }
    m
}

// To the greatest `u8`, where `next` takes the end down.
fn all() -> { m: u16 | m <= 256 } with {} {
    let mut m: u16 = 0;
    for _ in it: 0..=255u8 invariant m + it.end() <= it.start() + 255
        && it.start() <= it.end() + 1
    {
        m = m + 1;
    }
    m
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    for x in 3u8..=9 {
        need(x);
    }
    let mut n: u32 = 0;
    let mut last = 0u8;
    for x in 250u8..=255 {
        n = n + 1;
        last = x;
    }
    out.line(&f"{n} {last}")?; // expect: 6 255
    for x in (-128i8..=-126).rev() {
        out.line(&x)?;
    }
    // expect: -126
    // expect: -127
    // expect: -128
    // `usize` and `isize`, which the generated family leaves out.
    let mut n: u8 = 0;
    for x in greatest::<usize>() - 1..=greatest::<usize>() {
        if x > 0 {
            n = n + 1;
        }
    }
    out.line(&n)?; // expect: 2
    let mut n: u8 = 0;
    for x in (least::<isize>()..=least::<isize>() + 1).rev() {
        if x < 0 {
            n = n + 1;
        }
    }
    out.line(&n)?;                     // expect: 2
    out.line(&sum(&[1, 2, 3, 4], 3))?; // expect: 10
    out.line(&spread(4, 9))?;          // expect: 5
    let mut a = [0u8; 64];
    a[0] = 1;
    a[63] = 1;
    out.line(&ones(&a))?; // expect: 2
    out.line(&all())?;    // expect: 256
    // From both ends, meeting in the middle, and empty after.
    let mut it = 3u8..=5;
    let (p, q, r) = (it.next(), it.next_back(), it.next());
    out.line(&f"{p:?} {q:?} {r:?} {it.next():?} {it.next_back():?}")?;
    // expect: Some(3) Some(5) Some(4) None None
    let mut it = 0u8..=0;
    let (p, q) = (it.next_back(), it.next());
    out.line(&f"{p:?} {q:?}")?; // expect: Some(0) None
    // Through adapters.
    let b: [u8; 3] = [10, 20, 30];
    for (i, x) in (1..=2).enumerate() {
        out.line(&f"{i} {b[x]}")?;
    }
    // expect: 0 20
    // expect: 1 30
    for (x, y) in (0..=2).zip((0..=2).rev()).skip(2) {
        out.line(&f"{b[x]} {b[y]}")?;
    }
    // expect: 30 10
    out.line(&f"{(1u8..=3):?}")?; // expect: RangeInclusive { start: 1, end: 3 }
    Ok(())
}
