// Whether a type with a function in it has a `next_back` may not be known
// until what the function may do is: an impl for a function's type is
// found by its effects, and `quiet`'s are inferred with `back`'s. So what
// `it` gives isn't taken to be what its `next` says alone, which `same`,
// the same iterator once they're known, gives the other way round too
// (0.132.3, lemma E1 of docs/82-item-invariants.md).
#[derive(Discard)]
struct Each<F> { f: F, n: u8 }

impl<F> Iterator for Each<F> {
    type Item = u8;
    effect e = {};

    fn next(&mut self) -> Option<{ v: u8 | v < 10 }> {
        if self.n < 3 {
            self.n = self.n + 1;
            Some(self.n)
        } else {
            None
        }
    }
}

impl DoubleEndedIterator for Each<fn(u8) -> u8> {
    fn next_back(&mut self) -> Option<u8> { Some(200) }
}

fn quiet(n: u8) -> u8 {
    if n == 0 { 0 } else { back(n - 1) }
}

fn back(n: u8) -> u8 {
    let mut it = Each { f: quiet, n };
    let _ = it.next();
    let same: Each<fn(u8) -> u8> = it;
    let mut last: u8 = 0;
    for v in same.rev() {
        let w: { w: u8 | w < 10 } = v;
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
// error: can't prove `w < 10` for `w`
