// What's behind a `&mut` the result can hold isn't done changing when the
// function returns: the result writes `usize`s, and `get` reads one, so a
// postcondition can only say what it was, `old(..)`.
#[derive(Copy, Discard)]
struct Counter { n: usize }

impl Counter {
    #[measure]
    fn get(&self) -> usize { self.n }

    fn slot(&mut self) -> &mut usize ensures self.get() == old(self.get()) { &mut self.n }
}

fn main() {}
// error: `ensures` can't name `self.get()` at return: the result can write values of `usize` through what `self` lends it, until that borrow ends, and `self.get()` reads a `usize`; write `old(..)`
