// A measure that reads into a type parameter with a bound: the impl of the
// bound may give a `&mut f32` into it, so what's in it may be what the
// result points to.
trait Wide {
    #[measure]
    fn wide(&self) -> usize;
    fn weight(&mut self) -> &mut f32;
}

struct Layer<T: Wide> { t: T, scale: f32 }

impl<T: Wide> Layer<T> {
    #[measure]
    fn wide(&self) -> usize { self.t.wide() }

    fn scale(&mut self) -> &mut f32 ensures self.wide() == old(self.wide()) { &mut self.scale }
}

fn main() {}
// error: `ensures` can't name `self.wide()` at return: the result can write values of `f32` through what `self` lends it, until that borrow ends, and what `self.wide()` reads isn't known; write `old(..)`
