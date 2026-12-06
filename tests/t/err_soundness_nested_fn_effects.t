// A nested function's bound says its `I`'s `e` is nothing. The function
// around it has an `I` of its own that may do anything, and says `with {}`:
// its `it.next()` after the nested one was taken to do nothing, and `main`
// ran a `panic` it didn't say (retrospective 27).
fn outer<I: Iterator<Item = u8> + Discard>(mut it: I) -> u8 with {} {
    fn inner<I: Iterator<Item = u8, e = {}> + Discard>(mut j: I) -> u8 with {} {
        match j.next() {
            Some(v) => v,
            None => 0,
        }
    }
    match it.next() {
        Some(v) => v,
        None => inner(0u8..1),
    }
}

#[derive(Discard)]
struct Loud { n: u8 }

impl Iterator for Loud {
    type Item = u8;
    effect e = panic;

    fn next(&mut self) -> Option<u8> with panic {
        if self.n == 0 {
            panic("loud");
        }
        self.n = self.n - 1;
        Some(self.n)
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    out.line(&outer(Loud { n: 0 }))?;
    Ok(())
}
// error: `next` may have the effects `I::e`, but `outer` doesn't say `with I::e`
