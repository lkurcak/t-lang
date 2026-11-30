// Through a `&mut Pixel`, what's in a pixel can be written too: `q.r` is
// in one, which may be the one the result points to.
#[derive(Copy, Discard)]
struct Pixel { r: u8, g: u8 }

#[derive(Discard)]
struct Picture { p: Pixel, q: Pixel }

impl Picture {
    fn first(&mut self) -> &mut Pixel ensures self.q.r == old(self.q.r) { &mut self.p }
}

fn main() {}
// error: `ensures` can't name `self.q.r` at return: the result can write values of `Pixel` through what `self` lends it, until that borrow ends, and `self.q.r` is in a `Pixel`; write `old(..)`
