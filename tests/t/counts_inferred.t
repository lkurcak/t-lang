// A variable a `for` changes by at most one with each value its iterator
// gives, up or down, is bounded by what the iterator had at most as the
// loop started, with no invariant written: the checker infers it (step
// 123, docs/123-counts-inferred.md).
use alloc::list::List;

// Advent of Code's third day (t-aoc26): a count of a string's lines.
fn count_lines(s: &str) -> usize with {} {
    let mut height: usize = 0;
    for _line in s.lines() {
        height += 1;
    }
    height
}

// t-chess's repetitions, whose invariant is now inferred, after the loop
// too.
fn repetitions(history: &List<u64>, g: u64) -> { n: usize | n <= history.len() } with {} {
    let mut count: usize = 0;
    for old in history.iter() {
        if *old == g {
            count = count + 1;
        }
    }
    count
}

// An index kept by hand indexes another slice as long; a count of what
// agrees is at most the length.
fn same(a: &[u64], b: { b: &[u64] | b.len() == a.len() }) -> { n: usize | n <= a.len() } with {} {
    let mut i: usize = 0;
    let mut n: usize = 0;
    for x in a {
        if *x == b[i] {
            n = n + 1;
        }
        i = i + 1;
    }
    n
}

// Counting down from the length: never below what's left.
fn left(s: &[u8]) -> usize with {} {
    let mut left = s.len();
    for _x in s {
        left -= 1;
    }
    left
}

// A `u8` count of an array of 255: what it had at most fits.
fn small(a: &[u8; 255]) -> u8 with {} {
    let mut n: u8 = 0;
    for x in a {
        if *x > 1 {
            n += 1;
        }
    }
    n
}

// Each path adds at most one: a `continue`, both branches, a value
// skipped, and a `break`.
fn paths(a: &[u8; 255]) -> u8 with {} {
    let mut n: u8 = 0;
    for x in it: a {
        if *x == 3 {
            n += 1;
            continue;
        }
        if *x == 4 {
            let _ = it.next();
        }
        if *x > 5 {
            n += 1;
        } else {
            n = n + 1;
        }
        if *x == 7 {
            break;
        }
    }
    n
}

// Set back to 0 now and then, which is no more than it was.
fn runs(a: &[u8; 255]) -> u8 with {} {
    let mut run: u8 = 0;
    let mut best: u8 = 0;
    for x in a {
        if *x == 0 {
            run = 0;
        } else {
            run += 1;
        }
        if run > best {
            best = run;
        }
    }
    best
}

// An inner loop's count, from 0 each time round the outer one.
fn widest(rows: &[&[u8]]) -> usize with {} {
    let mut w: usize = 0;
    for row in rows {
        let mut k: usize = 0;
        for _c in *row {
            k += 1;
        }
        if k > w {
            w = k;
        }
    }
    w
}

// Of the adapters: what `filter` gives, `enumerate`'s pairs, a string's
// characters and words.
fn evens(a: &[u8; 255]) -> u8 with {} {
    let mut n: u8 = 0;
    for _x in a.iter().filter(|x| **x % 2 == 0) {
        n += 1;
    }
    n
}

fn pairs(s: &str) -> usize with {} {
    let mut n: usize = 0;
    for (_i, _c) in s.chars().enumerate() {
        n += 1;
    }
    n
}

fn words(s: &str) -> usize with {} {
    let mut n: usize = 0;
    for _w in s.split_whitespace() {
        n += 1;
    }
    n
}

// Generic in its iterator: what it has at most is a `usize`.
fn count_of<I: BoundedIterator>(it: I) -> usize with I::e where I: Discard, I::Item: Discard {
    let mut n: usize = 0;
    for _x in it {
        n += 1;
    }
    n
}

// In a closure's body.
fn in_closure(s: &[u8]) -> usize with {} {
    let f = |t: &[u8]| {
        let mut n: usize = 0;
        for _x in t {
            n += 1;
        }
        n
    };
    f(s)
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&count_lines("a\nb\n"))?; // expect: 2
    let mut h: List<u64> = List::new();
    h.push(3);
    h.push(4);
    h.push(3);
    out.line(&repetitions(&h, 3))?;           // expect: 2
    out.line(&same(&[1, 2, 3], &[1, 0, 3]))?; // expect: 2
    out.line(&left(&[1, 2, 3]))?;             // expect: 0
    let mut a = [2u8; 255];
    a[0] = 0;
    a[1] = 3;
    a[2] = 4;
    a[9] = 7;
    out.line(&small(&a))?; // expect: 254
    out.line(&paths(&a))?; // expect: 9
    out.line(&runs(&a))?;  // expect: 254
    let (r0, r1, r2) = ([1u8, 2], [1u8, 2, 3], [9u8; 0]);
    let rows: [&[u8]; 3] = [&r0, &r1, &r2];
    out.line(&widest(&rows))?;       // expect: 3
    out.line(&evens(&a))?;           // expect: 253
    out.line(&pairs("ab cd e"))?;    // expect: 7
    out.line(&words("ab cd e"))?;    // expect: 3
    out.line(&count_of(a.iter()))?;  // expect: 255
    out.line(&in_closure(&[1, 2]))?; // expect: 2
    Ok(())
}
