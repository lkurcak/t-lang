// A struct whose bound says `B::Num` is `A::Num` can't hold layers whose
// numbers differ.
// error: `<Scale<f64> as Layer>::Num` is `f64`, but `Seq` needs it to be `f32`
trait Layer {
    type Num: Float;
}

#[derive(Discard)]
struct Scale<F: Float> { k: F }

impl<F: Float> Layer for Scale<F> {
    type Num = F;
}

#[derive(Discard where A: Discard, B: Discard)]
struct Seq<A: Layer, B: Layer<Num = A::Num>> { a: A, b: B }

fn main() {
    let _s = Seq { a: Scale { k: 3.0f32 }, b: Scale { k: 0.5f64 } };
}
