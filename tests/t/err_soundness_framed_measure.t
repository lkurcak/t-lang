// A measure that reads a place of a type the result writes: `depth()`
// reads a `u8`.
use alloc::list::List;

#[derive(Discard)]
struct Image { depth: u8, px: List<u8> }

impl Image {
    #[measure]
    fn depth(&self) -> u8 { self.depth }

    fn bytes(&mut self) -> &mut [u8] ensures self.depth() == old(self.depth()) {
        self.px.as_mut_slice()
    }
}

fn main() {}
// error: `ensures` can't name `self.depth()` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `self.depth()` reads a `u8`; write `old(..)`
