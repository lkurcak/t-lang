// A result's refinement names what's behind a `&mut` at return only of a
// call-scoped parameter, or of one whose borrow outlives the call only
// through a result that can't write it: here the result writes a `u8`,
// and `c.n` is one.
#[derive(Discard)]
struct C { n: u8 }

fn f<'a>(c: &'a mut C) -> { r: &'a mut u8 | c.n == 0 } { &mut c.n }

fn main() {}
// error: the result's refinement can't name `c.n` at return: the result can write values of `u8` through what `c` lends it, until that borrow ends, and `c.n` is a `u8`; write `old(..)`
