// A reference a call gives, not a place: nothing's proved again of what
// it points to after the next call it's lent to, so every value that call
// may write there must have what the reference says.
trait Mk {
    fn mk() -> Self;
}

impl Mk for u32 {
    fn mk() -> u32 { 0 }
}

fn reset<T: Mk + Discard>(a: &mut T) {
    *a = T::mk();
}

fn same<'a>(a: &'a mut { v: u32 | v > 0 }) -> &'a mut { v: u32 | v > 0 } { a }

fn main() {
    let mut a: { v: u32 | v > 0 } = 1;
    reset(same(&mut a));
    let _ = a;
}
// error: can't prove `v > 0` of what `reset` may write behind argument `a`: `T: Mk` can make or change a value of it
