// A projection said to be a type with itself in it: working it out would
// never end, so it's refused where it's said (lemma N2 of
// docs/127-collect.md).
// error: equality bound `T::X = <T::X as Two>::Y` goes round
trait Two {
    type Y;
}

trait Tr {
    type X: Two;
}

fn f<T: Tr<X = <T::X as Two>::Y>>(x: T::X) -> T::X { x }

fn main() {}
