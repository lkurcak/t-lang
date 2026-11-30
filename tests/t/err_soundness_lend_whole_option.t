// A place lent as what's in an `Option` behind the `&mut`, not as the
// whole of what it points to: what's declared there is the `Option`'s
// type argument's, which nothing proves again after the call.
trait Mk {
    fn mk() -> Self;
}

impl Mk for u32 {
    fn mk() -> u32 { 0 }
}

fn fill<T: Mk + Discard>(o: &mut Option<T>) {
    *o = Some(T::mk());
}

fn main() {
    let mut o: Option<{ v: u32 | v > 0 }> = None;
    fill(&mut o);
    let _ = o;
}
// error: can't prove `v > 0` of what `fill` may write behind argument `o`: `T: Mk` can make or change a value of it
// error: can't prove `v > 0` for `o` after the call to `fill`
