// Whether an adapter with a function in it has a `next_back`, and so what
// it gives from the back, may not be known until what the function may do
// is: `quiet`'s effects are inferred with `back`'s. So what `it` gives
// isn't taken to be what its `a` does, as its `next` gives, while the same
// iterator, once they're known, gives its `b`'s from the back (0.132.3,
// lemma E1 of docs/82-item-invariants.md).
use core::ops::Range;

#[derive(Discard where A: Discard, B: Discard, F: Discard)]
struct Wrap<A, B, F> { a: A, b: B, f: F }

impl<A: Iterator, B, F> Iterator for Wrap<A, B, F> {
    type Item = A::Item;
    effect e = A::e;

    fn next(&mut self) -> Option<A::Item> with A::e { self.a.next() }
}

impl<A: Iterator<Item = u8>> DoubleEndedIterator for Wrap<A, Range<u8>, fn(u8) -> u8> {
    fn next_back(&mut self) -> Option<A::Item> with A::e { self.b.next() }
}

fn wrap<A: Iterator, B, F>(a: A, b: B, f: F) -> Wrap<A, B, F> { Wrap { a, b, f } }

fn quiet(n: u8) -> u8 {
    if n == 0 { 0 } else { back(n - 1) }
}

fn back(n: u8) -> u8 {
    let it = wrap(0u8..8, 100u8..200, quiet);
    let same: Wrap<Range<u8>, Range<u8>, fn(u8) -> u8> = it;
    let mut last: u8 = n;
    for v in same.rev() {
        let w: { w: u8 | w < 8 } = v;
        last = w;
        break;
    }
    last
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    out.line(&back(0))?;
    Ok(())
}
// error: can't prove `w < 8` for `w`
