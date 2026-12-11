// `it.chain(other)` gives `it`'s values, then `other`'s, and `once(v)` gives
// `v` alone: so a parser can take its input's lines with an empty one after
// them (docs/131-queues-and-chains.md).
use alloc::list::List;
use core::iter::{Chain, once};

/// Gives 1, then `None`, then 2: it isn't fused. `chain` asks it for no
/// more once it's said `None`.
#[derive(Discard)]
struct Flicker { n: u8 }

impl Iterator for Flicker {
    type Item = u8;
    effect e = panic;

    fn next(&mut self) -> Option<u8> with panic {
        self.n = self.n + 1;
        if self.n == 2 { None } else { Some(self.n) }
    }
}

/// Two iterators of the same items, one after the other, generic in both.
fn both<I: Iterator, J: Iterator<Item = I::Item>>(a: I, b: J) -> Chain<I, J> { a.chain(b) }

/// Each paragraph's lines, joined, where a blank line or the end closes
/// one: the end is a blank line after the last.
fn paragraphs(text: &str) -> List<List<&str>> with alloc {
    let mut out: List<List<&str>> = List::new();
    let mut open: List<&str> = List::new();
    for line in text.lines().chain(once("")) {
        if line.is_empty() {
            if !open.is_empty() {
                out.push(open);
                open = List::new();
            }
        } else {
            open.push(line);
        }
    }
    out
}

/// `once` knows how many it has, so its index can't overflow.
fn first_index<T: Discard>(v: T) -> usize with {} {
    let mut n = 0;
    for (i, _v) in once(v).enumerate() {
        n = i;
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l: List<usize> = (0usize..3).chain(5..7).collect();
    out.line(&l.join(" "))?; // expect: 0 1 2 5 6
    let r: List<usize> = (0usize..3).chain(5..7).rev().collect();
    out.line(&r.join(" "))?; // expect: 6 5 2 1 0
    // From both ends: each value once, from whichever end gets to it.
    let mut c = (0usize..2).chain(5..7);
    let mut seen: List<usize> = List::new();
    loop {
        match c.next() {
            Some(x) => seen.push(x),
            None => break,
        }
        match c.next_back() {
            Some(x) => seen.push(x),
            None => break,
        }
    }
    out.line(&seen.join(" "))?; // expect: 0 6 1 5
    let f: List<u8> = (Flicker { n: 0 }).chain(once(9u8)).collect();
    out.line(&f.join(" "))?; // expect: 1 9
    let g: List<u8> = both(
        once(1u8),
        both(core::iter::once(2u8), [3u8, 4].iter().map(|x| *x)),
    ).collect();
    out.line(&g.join(" "))?; // expect: 1 2 3 4
    for p in paragraphs("a\nb\n\nc").iter() {
        out.line(&p.join("+"))?;
    }
    // expect: a+b
    // expect: c
    out.line(&paragraphs("a\n\n").len())?; // expect: 1
    out.line(&paragraphs("").len())?;      // expect: 0
    let o = once('x');
    out.line(&o.len())?;                 // expect: 1
    out.line(&once(7u8).rev().count())?; // expect: 1
    out.line(&first_index("only"))?;     // expect: 0
    Ok(())
}
