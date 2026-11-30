// A field of the type parameter the result writes, named whole: its value
// is a place of that type, which the result may point to. From step 85,
// whole values in predicates, to step 108, any field of a lend-framed
// parameter could be named, as lemma L2 of docs/59 took a field to be an
// integer or a `bool`. This body is honest, lending `u`, but the signature
// didn't say so: what kept a dishonest one out was only that a body
// forgets what it lends, so can't prove `t` unchanged while the result
// points to it (docs/109-what-a-lend-keeps.md).
#[derive(Discard)]
struct Slot<T> { t: T, u: T }

impl<T> Slot<T> {
    fn other(&mut self) -> &mut T ensures self.t == old(self.t) { &mut self.u }
}

fn main() {}
// error: `ensures` can't name `self.t` at return: the result can write values of `T` through what `self` lends it, until that borrow ends, and `self.t` is a `T`; write `old(..)`
