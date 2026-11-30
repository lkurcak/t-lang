// A whole value with a place of a type the result writes in it: `q` has
// `u8`s, any of which may be what the result points to.
#[derive(Copy, Discard, Eq)]
struct Pixel { r: u8, g: u8 }

#[derive(Discard)]
struct Picture { p: Pixel, q: Pixel }

impl Picture {
    fn red(&mut self) -> &mut u8 ensures self.q == old(self.q) { &mut self.p.r }
}

fn main() {}
// error: `ensures` can't name `self.q` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `self.q` has a `u8` in it; write `old(..)`
