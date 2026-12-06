// An impl's bounds are made as the impls are collected: one that goes
// round through an impl written after it is found once they're all known
// (`Checker::bounds_end`). This impl has no methods, whose bounds would
// be its own and theirs.
// error: equality bound `T::X = <W<T> as Tr>::Y` goes round
trait Has {
    type X;
}

trait Tr {
    type Y;
}

#[derive(Discard where U: Discard)]
struct W<U> { u: U }

trait Go {}

#[derive(Discard where T: Discard)]
struct S<T> { t: T }

impl<T: Has<X = <W<T> as Tr>::Y>> Go for S<T> {}

impl<U: Has> Tr for W<U> {
    type Y = Option<U::X>;
}

fn main() {}
