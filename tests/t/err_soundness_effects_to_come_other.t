// Which impl is a type's, with a function in it, may not be known until
// what the function may do is: `loud`'s effects are inferred with
// `front`'s, and until they are the first impl below matches `it`'s type
// alone, while the second is the one once it's known that `loud` may
// panic. So what `it` gives isn't taken from the first, which says it's
// what its `a` gives (0.132.3, lemma E1 of docs/82-item-invariants.md).
use core::ops::Range;
sealed trait Quiet {}

impl Quiet for fn(u8) -> u8 {}

#[derive(Discard where A: Discard, B: Discard, F: Discard)]
struct Both<A, B, F> { a: A, b: B, f: F }

impl<A: Iterator, B, F: Quiet> Iterator for Both<A, B, F> {
    type Item = A::Item;
    effect e = A::e;

    fn next(&mut self) -> Option<A::Item> with A::e { self.a.next() }
}

impl<B: Iterator> Iterator for Both<Range<u8>, B, fn(u8) -> u8 with panic> {
    type Item = B::Item;
    effect e = B::e;

    fn next(&mut self) -> Option<B::Item> with B::e { self.b.next() }
}

fn both<A: Iterator, B, F>(a: A, b: B, f: F) -> Both<A, B, F> { Both { a, b, f } }

fn loud(n: u8) -> u8 {
    if n > 200 { panic("too loud") } else { front(n) }
}

fn front(n: u8) -> u8 {
    let it = both(0u8..8, 100u8..200, loud);
    let same: Both<Range<u8>, Range<u8>, fn(u8) -> u8 with panic> = it;
    let mut first: u8 = n;
    for v in same {
        let w: { w: u8 | w < 8 } = v;
        first = w;
        break;
    }
    first
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    out.line(&front(0))?;
    Ok(())
}
// error: can't prove `w < 8` for `w`
