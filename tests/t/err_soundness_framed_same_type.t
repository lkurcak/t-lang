// The result writes `u8`s, and `depth` is a `u8`: which `u8`s the result
// reaches its type doesn't say, so it may be `depth`, and what's said of
// it at return needn't hold when the borrow ends.
use alloc::list::List;

#[derive(Discard)]
struct Image { depth: u8, px: List<u8> }

impl Image {
    fn bytes(&mut self) -> &mut [u8] ensures self.depth == old(self.depth) {
        self.px.as_mut_slice()
    }
}

fn main() {}
// error: `ensures` can't name `self.depth` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `self.depth` is a `u8`; write `old(..)`
