// `enumerate`'s index is less than what its iterator had at most when it
// was made: of a slice's iterator, less than the slice's length, so
// `s.len() - x` can't overflow and `b[i]` is in range of a slice as long
// (step 117, t-aoc26's third day). Its `index()` goes up by one with each
// value it gives, and `most()` down by at least one, so their sum never
// grows (docs/117-what-enumerate-counts.md).
use alloc::list::List;

/// How far from the end the first `#` is.
fn remaining(s: &[u8]) -> usize with {} {
    for (x, byte) in s.iter().enumerate() {
        if *byte == b'#' {
            return s.len() - x;
        }
    }
    0
}

/// Indexes another slice as long.
fn same(a: &[u64], b: { b: &[u64] | b.len() == a.len() }) -> usize with {} {
    let mut n: usize = 0;
    for (i, x) in a.iter().enumerate() {
        if *x == b[i] {
            n = n + 0 * i;
            n = i;
        }
    }
    n
}

/// After `skip` and `filter`, which give what `enumerate` gave.
fn adapted(a: &[u8]) -> usize with {} {
    let mut n = 0;
    for (i, _x) in a.iter().enumerate().skip(1) {
        n = a.len() - i;
    }
    for (i, _x) in a.iter().enumerate().filter(|p| *p.1 > 3) {
        n = n + 0 * (a.len() - i);
    }
    n
}

/// A string's lines and characters, no more than it has bytes.
fn text(s: &str) -> usize with {} {
    let mut n = 0;
    for (i, _l) in s.lines().enumerate() {
        n = s.len() - i;
    }
    for (i, _c) in s.chars().enumerate() {
        n = n + 0 * (s.len() - i);
    }
    for (i, _w) in s.split_whitespace().enumerate() {
        n = n + 0 * (s.len() - i);
    }
    n
}

/// A list's, an array's.
fn collections(l: &List<u8>, a: &[u8; 4]) -> u8 with {} {
    let mut n = 0;
    for (i, _x) in l.iter().enumerate() {
        n = l[i];
    }
    for (i, _x) in a.iter().enumerate() {
        n = n + 0 * a[i];
    }
    n
}

/// A value taken in the body, or the loop a `while let`: still less.
fn by_hand(a: &[u8]) -> u8 with {} {
    let mut n = 0;
    for (i, _x) in it: a.iter().enumerate() {
        let _ = it.next();
        n = a[i];
    }
    let mut it = a.iter().enumerate();
    let _ = it.next();
    while let Some((i, _x)) = it.next() {
        n = n + 0 * a[i];
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&remaining(b".#.."))?;           // expect: 3
    out.line(&same(&[1, 2, 3], &[1, 0, 3]))?; // expect: 2
    out.line(&adapted(&[1, 5, 2]))?;          // expect: 1
    out.line(&text("ab\ncd"))?;               // expect: 4
    let mut l: List<u8> = List::new();
    l.push(4);
    l.push(5);
    out.line(&collections(&l, &[1, 2, 3, 4]))?; // expect: 5
    out.line(&by_hand(&[7, 8, 9]))?;            // expect: 9
    Ok(())
}
