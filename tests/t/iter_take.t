// `Iterator::take`: at most `n` values, and the checker knows how many.
use core::iter::{ExactSizeIterator, Iterator};

/// Gives 0, 1, 2, .. and says how often it was asked.
#[derive(Discard)]
struct Asked<'a> { times: &'a mut u32 }

impl<'a> Iterator for Asked<'a> {
    type Item = u32;
    effect e = panic;

    fn next(&mut self) -> Option<u32> with panic {
        *self.times += 1;
        Some(*self.times)
    }
}

/// The count needs no check: it's what `take` says it gives.
fn first_two(xs: { xs: &[u8] | xs.len() == 3 }) -> { n: usize | n == 2 } with {} {
    let mut n = 0usize;
    for _ in it: xs.iter().take(2) invariant n + it.len() == 2 {
        n = n + 1;
    }
    n
}

/// Of fewer than it takes, all there are.
fn all(xs: { xs: &[u8] | xs.len() == 3 }) -> { n: usize | n == 3 } with {} {
    let mut n = 0usize;
    for _ in it: xs.iter().take(9) invariant n + it.len() == 3 {
        n = n + 1;
    }
    n
}

/// Its values, and indices that are in range.
fn main(mut os: std::Os) -> Result<(), std::io::Error> with panic {
    let xs = [5u8, 6, 7];
    os.stdout.line(first_two(xs.as_slice()))?; // expect: 2
    os.stdout.line(all(xs.as_slice()))?;       // expect: 3
    for x in xs.as_slice().iter().take(2) {
        os.stdout.put(x)?;
    }
    os.stdout.line("")?;                                               // expect: 56
    os.stdout.line(xs.as_slice().iter().take(0).count())?;             // expect: 0
    os.stdout.line(xs.as_slice().iter().take(2).enumerate().count())?; // expect: 2

    // It never asks for one more than it gives.
    let mut times = 0u32;
    os.stdout.line((Asked { times: &mut times }).take(3).count())?; // expect: 3
    os.stdout.line(times)                                           // expect: 3
}
