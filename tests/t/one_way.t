// What a loop changes, known as it starts, is guessed to only go up, and
// to only go down, and each guess the body proves is kept as an invariant,
// with none written: a list a loop pushes to is at least as long as it
// was, and an index counted down from a length is at most it (step 130,
// docs/130-one-way.md).
use alloc::list::List;
use core::iter::BoundedIterator;

// Advent of Code's eighth day (t-aoc26): what was last before the loop
// is still there, as `push` only makes the list longer.
fn repeat_last(values: &mut List<u64>, times: &[u8]) with alloc {
    if values.len() == 0 {
        return;
    }
    let last = values.len() - 1;
    for _t in times {
        let v = values[last];
        values.push(v);
    }
}

// t-life's: a power of two, from 1, is never 0.
fn halve(n: u32, k: u32) -> u32 with {} {
    let mut r: u32 = 1;
    let mut i: u32 = 0;
    while i < k {
        if r < 1000 {
            r = r * 2;
        }
        i = i + 1;
    }
    n / r
}

// t-libs' rand: counting down from the length, an index is in range.
fn largest(s: &[u8]) -> u8 with {} {
    let mut i = s.len();
    let mut best: u8 = 0;
    while i > 0 {
        i -= 1;
        if s[i] > best {
            best = s[i];
        }
    }
    best
}

// A field, through a reference.
#[derive(Discard)]
struct Tally { n: u64 }

fn per(t: &mut Tally, k: u32) -> u64 with {} {
    if t.n == 0 {
        return 0;
    }
    let mut i: u32 = 0;
    while i < k {
        if t.n < 1000 {
            t.n = t.n + 1;
        }
        i = i + 1;
    }
    1000 / t.n
}

// A list lent `&mut`, grown in a `loop`.
fn grow(l: &mut List<u8>, k: usize) with alloc {
    if l.len() == 0 {
        return;
    }
    let mut i: usize = 0;
    loop {
        if i >= k {
            break;
        }
        let first = l[0];
        l.push(first);
        i = i + 1;
    }
}

// A variable a `for` counts with, which only goes up as well: a count's
// guesses bound it above, and that it only goes up below.
fn above(a: &[u8]) -> u8 with {} {
    let mut v: u8 = 10;
    let mut s: u8 = 0;
    for _x in a {
        if v < 200 {
            v = v + 1;
        }
        s = v - 10;
    }
    s
}

// A field that's what such a variable is, which only goes up as the
// variable does: its guess holds only with the variable's, so the two are
// guessed in one walk (0.139.1; refused in a second stage, as the field's
// guess fell in the first, where the variable had only a count's).
#[derive(Discard)]
struct Seen { x: u8 }

fn both_above(a: &[u8]) -> u8 with {} {
    let mut v: u8 = 10;
    let mut s = Seen { x: 10 };
    for _x in a {
        if v < 200 {
            v = v + 1;
        }
        s.x = v;
    }
    (v - 10) / 2 + (s.x - 10) / 2
}

// Such a variable four loops deep, each of which may change it: that it
// only goes up is kept at each (0.139.1).
fn deep(m: usize) -> u8 with {} {
    let mut v: u8 = 10;
    for r in 0..m {
        for i0 in 0..r {
            for i1 in 0..i0 {
                for _i2 in 0..i1 {
                    if v < 200 {
                        v = v + 1;
                    }
                }
            }
        }
    }
    v - 10
}

// Generic in what the list holds: `len` is `List<T>`'s in each copy.
fn again<T: Copy>(values: &mut List<T>, times: usize) with alloc {
    if values.len() == 0 {
        return;
    }
    let mut i: usize = 0;
    while i < times {
        let v = values[0];
        values.push(v);
        i = i + 1;
    }
}

// In a closure's body.
fn in_closure(n: u32) -> u32 with {} {
    let f = |k: u32| {
        let mut r: u32 = 1;
        let mut i: u32 = 0;
        while i < k {
            if r < 100 {
                r = r + r;
            }
            i = i + 1;
        }
        n / r
    };
    f(3)
}

// A trait's measure, in code generic in its type: `next` says `most()`
// never grows, so it stays below what it was below as the loop started.
// The interpreter checks the guess of each copy's own `most`.
fn last_left<I: BoundedIterator<Item: Discard>>(it: &mut I, a: &[u8]) -> u8 with I::e {
    if it.most() >= a.len() {
        return 0;
    }
    let mut s: u8 = 0;
    loop {
        match it.next() {
            Some(_) => {},
            None => break,
        }
        s = a[it.most()];
    }
    s
}

// A guess that holds only where a count's does: `v` has counted at most
// five of `a`'s values, so `5 - v` is never below 0, and `x` only goes up
// from 1. As `x` changes in a loop that counts, its guess is made once a
// walk has found which way it went, and the first walk doesn't try it.
fn counted_up(a: &[u8; 5]) -> i64 with {} {
    let mut v: i64 = 0;
    let mut x: i64 = 1;
    for _y in a {
        if x < 1000 {
            x = x + (5 - v);
        }
        v = v + 1;
    }
    100 / x
}

// A start said only by a guess before it: as the second loop starts, `r`
// is what it was at the first loop's head, which no fact mentions but the
// guess that it only goes up from 1. So it's guessed to only go up again,
// and `t` with it, which holds only where `r` does. The first walk's trial
// takes a value as said as a walk with guesses would (0.138.2).
fn said_by_a_guess(n: i32, k: u32) -> i32 with {} {
    let mut r: i32 = 1;
    let mut i: u32 = 0;
    while i < k {
        if r < 1000 {
            r = r * 2;
        }
        i = i + 1;
    }
    let mut t: i32 = 1;
    let mut j: u32 = 0;
    while j < k {
        if t < 1000 && r < 1000 {
            t = t + r;
        }
        if r < 1000 {
            r = r * 2;
        }
        j = j + 1;
    }
    n / t
}

// A guess at an inner loop that holds only by what's counted at the outer
// one: `x` goes up in the inner loop only where `v <= 5`, which `v`'s count
// says. The first walk's trial assumes at the outer head that `v` is what
// it was, which says more, so it doesn't drop the guess (0.138.2).
fn inner_reads_a_count(a: &[u8; 5], k: u32) -> i64 with {} {
    let mut v: i64 = 0;
    let mut x: i64 = 1;
    for _y in a {
        if x >= 1 {
            let mut i: u32 = 0;
            while i < k {
                if x < 1000 {
                    x = x + (5 - v);
                }
                i = i + 1;
            }
        }
        v = v + 1;
    }
    100 / x
}

// What a walk after another doesn't try: the guess that `a` goes up by at
// most one with each `_i` falls, as `a` doubles, but in the walk that made
// it, its bound of three variables made products with `100 / a`'s, beside
// `n * n`, and their lemmas took all 64 the logic makes before `b >= 1`'s,
// which bounds `100 / b`. Past 64 the logic makes those that bring in the
// fewest variables first (0.139.2), so that walk proves `+` fits, which the
// walk after it, with fewer facts, doesn't try again.
fn halves(n: usize, _c: { c: &[u64] | c.len() == n * n }) -> u64 with {} {
    let mut a: u64 = 1;
    let mut b: u64 = 1;
    for _i in 0..n {
        let mut j: usize = 0;
        while j < n {
            if a < 1000 {
                a = a * 2;
            }
            if b < 1000 {
                b = b * 2;
            }
            j = j + 1;
        }
    }
    100 / a + 100 / b
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut values: List<u64> = List::new();
    values.push(4);
    values.push(7);
    repeat_last(&mut values, &[1, 2]);
    out.line(&values.len())?;        // expect: 4
    out.line(&halve(100, 3))?;       // expect: 12
    out.line(&largest(&[3, 9, 2]))?; // expect: 9
    let mut t = Tally { n: 5 };
    out.line(&per(&mut t, 5))?; // expect: 100
    let mut l: List<u8> = List::new();
    l.push(6);
    grow(&mut l, 3);
    out.line(&l.len())?;                // expect: 4
    out.line(&above(&[1, 2, 3]))?;      // expect: 3
    out.line(&both_above(&[1, 2, 3]))?; // expect: 2
    out.line(&deep(4))?;                // expect: 1
    let mut w: List<u8> = List::new();
    w.push(1);
    again(&mut w, 2);
    out.line(&w.len())?;        // expect: 3
    out.line(&in_closure(80))?; // expect: 10
    let v = [1u8, 2, 3];
    let mut it = v.iter();
    out.line(&last_left(&mut it, &[5, 6, 7, 8]))?;        // expect: 5
    out.line(&counted_up(&[1, 2, 3, 4, 5]))?;             // expect: 6
    out.line(&said_by_a_guess(1000, 3))?;                 // expect: 17
    out.line(&inner_reads_a_count(&[1, 2, 3, 4, 5], 2))?; // expect: 3
    out.line(&halves(2, &[0, 0, 0, 0]))?;                 // expect: 12
    Ok(())
}
