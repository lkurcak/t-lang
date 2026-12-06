// An equality bound can say a projection is a type with projections in
// it: `B: Layer<Num = A::Num>` in a struct's bounds, an impl's and a
// function's, and an opaque type's `Item` that's its parameter's
// (docs/127-collect.md).
trait Layer {
    type Num: Float;

    fn apply(&self, x: Self::Num) -> Self::Num;
}

#[derive(Discard)]
struct Scale<F: Float> { k: F }

impl<F: Float> Layer for Scale<F> {
    type Num = F;

    fn apply(&self, x: F) -> F { x * self.k }
}

/// Two layers of numbers of one type, `A`'s.
#[derive(Discard where A: Discard, B: Discard)]
struct Seq<A: Layer, B: Layer<Num = A::Num>> { a: A, b: B }

impl<A: Layer, B: Layer<Num = A::Num>> Layer for Seq<A, B> {
    type Num = A::Num;

    fn apply(&self, x: A::Num) -> A::Num { self.b.apply(self.a.apply(x)) }
}

fn run<L: Layer<Num = f32>>(l: &L) -> f32 { l.apply(2.0) }

/// `b` after `a`, whatever their numbers are, as long as they're the same.
fn both<A: Layer, B: Layer<Num = A::Num>>(a: &A, b: &B, x: A::Num) -> B::Num { b.apply(a.apply(x)) }

/// Its values after the first: of the same type as `it`'s.
fn later<I: Iterator + Discard>(it: I) -> impl Iterator<Item = I::Item> + Discard
where
    I::Item: Discard,
{ it.skip(1) }

/// Through a third: `C::Num` is `A::Num`, so `B::Num` is too.
fn through<A: Layer, C: Layer<Num = A::Num>, B: Layer<Num = C::Num>>(
    a: &A,
    b: &B,
    x: A::Num,
) -> A::Num { b.apply(a.apply(x)) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let s = Seq {
        a: Scale { k: 3.0f32 },
        b: Seq { a: Scale { k: 0.5f32 }, b: Scale { k: 10.0f32 } },
    };
    out.line(&run(&s))?;                                                // expect: 30.0
    out.line(&both(&Scale { k: 2.0f64 }, &Scale { k: 0.25f64 }, 8.0))?; // expect: 4.0
    out.line(
        &through::<Scale<f64>, Scale<f64>, Scale<f64>>(&Scale { k: 2.0 }, &Scale { k: 3.0 }, 1.0),
    )?; // expect: 6.0
    let mut sum = 0usize;
    for x in later(0usize..4) {
        sum = sum + x;
    }
    out.line(&sum)?; // expect: 6
    Ok(())
}
