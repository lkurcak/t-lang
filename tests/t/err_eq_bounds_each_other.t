// Two projections each said to be the other: one bound says it.
// error: equality bounds `A::X = B::X`, `B::X = A::X` go round
trait Tr {
    type X;
}

fn f<A: Tr<X = B::X>, B: Tr<X = A::X>>(x: A::X) -> B::X { x }

fn main() {}
