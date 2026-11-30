// A layer's method that doesn't say it keeps how wide it is: lent straight
// to it, the field is proved again after the call, of what it ensures,
// which isn't enough. Accepted, `w.b.inputs()` would be 9 where `w.k` is 4.
trait Layer {
    #[measure]
    fn inputs(&self) -> usize;
    fn grow(&mut self);
}

#[derive(Copy, Discard)]
struct L { n: usize }

impl Layer for L {
    #[measure]
    fn inputs(&self) -> usize { self.n }
    fn grow(&mut self) {
        self.n = 9;
    }
}

#[derive(Copy, Discard)]
struct W<B: Layer> { k: usize, b: { b: B | b.inputs() == k } }

impl<B: Layer> W<B> {
    fn poke(&mut self) {
        self.b.grow();
    }
}

fn main() {
    let mut w = W { k: 4, b: L { n: 4 } };
    w.poke();
    let _ = w;
}
// error: can't prove `b.inputs() == k` for field `b` of `W`
