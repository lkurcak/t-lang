// And in one of no values: it's the type that would hold itself.
struct A { x: [Option<A>; 0] }

fn main() {}
// error: `A` contains itself, so it would have infinite size
