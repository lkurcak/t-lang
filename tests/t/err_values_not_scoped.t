// What a `&mut` whose borrow can outlive the call points to at return
// can't be named, as for its fields (docs/85-values-in-predicates.md),
// where the result can write it: it's a `u8`, which the result writes.
fn keep<'a>(a: &'a mut u8) -> &'a mut u8 ensures *a == old(*a) { a }

fn main() {}
// error: `ensures` can't name `*a` at return: the result can write values of `u8` through what `a` lends it, until that borrow ends, and `*a` is a `u8`; write `old(..)`
