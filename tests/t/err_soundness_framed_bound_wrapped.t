// A trait's measure of a type whose impl hangs on a bound, `Wrap<T>`'s on
// `T: Wide`: which body it is isn't known where the signature is checked,
// and the impl's reads into `T`, whose bound may give a `&mut f32` into
// it.
trait Wide {
    #[measure]
    fn wide(&self) -> usize;
    fn weight(&mut self) -> &mut f32;
}

struct Wrap<T> { inner: T }

impl<T: Wide> Wide for Wrap<T> {
    #[measure]
    fn wide(&self) -> usize { self.inner.wide() }
    fn weight(&mut self) -> &mut f32 { self.inner.weight() }
}

struct Layer<T: Wide> { w: Wrap<T>, scale: f32 }

impl<T: Wide> Layer<T> {
    fn scale(&mut self) -> &mut f32 ensures self.w.wide() == old(self.w.wide()) { &mut self.scale }
}

fn main() {}
// error: `ensures` can't name `self.w.wide()` at return: the result can write values of `f32` through what `self` lends it, until that borrow ends, and what `self.w.wide()` reads isn't known; write `old(..)`
