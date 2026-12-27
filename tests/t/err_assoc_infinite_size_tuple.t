// `S<u8>` holds a `(u8, Option<S<u8>>)`, by what an impl says.
trait Tr { type Out; }

struct S<T: Tr> { x: <T as Tr>::Out }

impl Tr for u8 { type Out = (u8, Option<S<u8>>); }

fn main() {}
// error: contains itself through `<u8 as Tr>::Out`
