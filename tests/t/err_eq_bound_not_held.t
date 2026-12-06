// An impl whose bound says `Y::Num` is `X::Num` isn't one of a `Pair` of
// layers whose numbers differ.
// error: `go` needs its `R` to implement `Run`, and `Pair<A, B>` doesn't
trait Layer {
    type Num;
}

#[derive(Discard)]
struct A {}

#[derive(Discard)]
struct B {}

impl Layer for A {
    type Num = f32;
}

impl Layer for B {
    type Num = f64;
}

#[derive(Discard)]
struct Pair<X, Y> { x: X, y: Y }

trait Run {
    fn run(&self) -> u8;
}

impl<X: Layer, Y: Layer<Num = X::Num>> Run for Pair<X, Y> {
    fn run(&self) -> u8 { 1 }
}

fn go<R: Run>(r: &R) -> u8 { r.run() }

fn main() {
    let p = Pair { x: A {}, y: B {} };
    let _ = go(&p);
}
