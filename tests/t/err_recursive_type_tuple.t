// In a tuple, a value is held as it is, so this has no end.
struct A { x: (u8, Option<A>) }

fn main() {}
// error: `A` contains itself, so it would have infinite size
