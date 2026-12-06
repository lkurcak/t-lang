// A method's bound that goes round through a blanket impl written after
// it: `T: Tr` by that impl, whose `Y` is `Option<T::X>`.
// error: equality bound `T::X = Option<T::X>` goes round
trait Has {
    type X;
}

trait Tr {
    type Y;
}

#[derive(Discard)]
struct S {}

impl S {
    fn go<T: Has<X = <T as Tr>::Y>>(&self) {}
}

impl<U: Has> Tr for U {
    type Y = Option<U::X>;
}

fn main() {}
