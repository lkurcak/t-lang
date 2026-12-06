// What an impl works `<W<T> as Tr>::Y` out to has `T::X` in it: so the
// bound says `T::X` is a type with itself in it.
// error: equality bound `T::X = Box<T::X>` goes round
use alloc::boxed::Box;

trait Has {
    type X;
}

trait Tr {
    type Y;
}

#[derive(Discard where U: Discard)]
struct W<U> { u: U }

impl<U: Has> Tr for W<U> {
    type Y = Box<U::X>;
}

fn f<T: Has<X = <W<T> as Tr>::Y>>(x: T::X) -> T::X { x }

fn main() {}
