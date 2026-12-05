// An impl of `BoundedIterator` for one type of a generic iterator: the
// laws are proved from what `next` says there, not from its body, as its
// `Iterator` impl is for every `Repeat<T>` (docs/124-ranges-bounded.md).
// So `next` says how its measure moves, and code generic in a bounded
// iterator counts what it gives.
#[derive(Discard where T: Discard)]
struct Repeat<T> { left: usize, v: T }

impl<T> Repeat<T> {
    fn new(n: usize, v: T) -> { r: Repeat<T> | r.left() == n } { Repeat { left: n, v } }

    #[measure]
    fn left(&self) -> usize { self.left }
}

impl<T: Copy> Iterator for Repeat<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> { r: Option<T> | r.is_some() == (old(self.left()) > 0) }
    ensures
        self.left() + 1 == old(self.left()) || (self.left() == 0 && old(self.left()) == 0),
    {
        if self.left == 0 {
            return None;
        }
        self.left = self.left - 1;
        Some(self.v)
    }
}

impl BoundedIterator for Repeat<u8> {
    #[measure]
    fn most(&self) -> usize { self.left }
}

impl ExactSizeIterator for Repeat<u8> {}

/// Counts what it's given, which can't pass the greatest `usize`.
fn total<I: BoundedIterator>(it: I) -> usize with {I::e} where I::Item: Discard, I: Discard {
    it.count()
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    out.line(&total(Repeat::new(3, 7u8)))?; // expect: 3
    let n: { n: usize | n == 4 } = Repeat::new(4, 1u8).len();
    out.line(&n)?; // expect: 4
    for (i, x) in Repeat::new(2, 9u8).enumerate() {
        out.line(&(i + x as usize))?;
    }
    // expect: 9
    // expect: 10
    Ok(())
}
