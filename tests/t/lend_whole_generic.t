// A struct whose field's refinement relates two layers of generic types
// keeps it while it lends each to the layer's own method: what's lent
// straight to a call-scoped `&mut Self` needs its refinement only once
// the call returns, where it's proved again of what the method ensures
// (docs/109-what-a-lend-keeps.md).
trait Layer {
    #[measure]
    fn inputs(&self) -> usize;

    #[measure]
    fn outputs(&self) -> usize;

    fn forward(
        &mut self,
        x: { x: usize | x == self.inputs() },
    ) -> { y: usize | y == old(self.outputs()) }
    ensures
        self.inputs() == old(self.inputs()) && self.outputs() == old(self.outputs());
}

/// Takes `i` wide, gives `o` wide, and counts its calls.
#[derive(Copy, Discard)]
struct Wide { i: usize, o: usize, calls: u8 }

impl Layer for Wide {
    #[measure]
    fn inputs(&self) -> usize { self.i }

    #[measure]
    fn outputs(&self) -> usize { self.o }

    fn forward(
        &mut self,
        x: { x: usize | x == self.inputs() },
    ) -> { y: usize | y == old(self.outputs()) } {
        if self.calls < 100 {
            self.calls = self.calls + 1;
        }
        let _ = x;
        self.o
    }
}

#[derive(Discard where A: Discard, B: Discard)]
struct Seq<A: Layer, B: Layer> { a: A, b: { b: B | b.inputs() == a.outputs() } }

impl<A: Layer, B: Layer> Layer for Seq<A, B> {
    #[measure]
    fn inputs(&self) -> usize { self.a.inputs() }

    #[measure]
    fn outputs(&self) -> usize { self.b.outputs() }

    fn forward(
        &mut self,
        x: { x: usize | x == self.inputs() },
    ) -> { y: usize | y == old(self.outputs()) } {
        let h = self.a.forward(x);
        self.b.forward(h)
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut net = Seq { a: Wide { i: 3, o: 5, calls: 0 }, b: Wide { i: 5, o: 2, calls: 0 } };
    out.line(&net.forward(3))?; // expect: 2
    out.line(&net.forward(3))?; // expect: 2
    out.line(&net.b.calls)?;    // expect: 2
    Ok(())
}
