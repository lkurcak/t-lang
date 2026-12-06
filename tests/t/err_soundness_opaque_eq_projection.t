// An opaque type that says its `Num` is `A::Num` must stand for a type
// whose `Num` is: `B`'s may not be.
// error: needs `B::Num` to be `A::Num`, and nothing says it is
trait Layer {
    type Num;
}

fn wrap<A: Layer, B: Layer + Discard>(_a: &A, b: B) -> impl Layer<Num = A::Num> + Discard { b }

fn main() {}
