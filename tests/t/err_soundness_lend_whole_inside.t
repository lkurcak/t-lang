// What's declared inside the type a parameter is lent as, a list's
// elements, isn't proved again after the call: every value the callee may
// write there must have it, and `T: Mk` makes one that needn't.
use alloc::list::List;

trait Mk {
    fn mk() -> Self with alloc;
}

impl Mk for List<u8> {
    fn mk() -> List<u8> with alloc {
        let mut l = List::new();
        l.push(7);
        l
    }
}

fn reset<T: Mk + Discard>(a: &mut T) with alloc {
    *a = T::mk();
}

fn main() with alloc {
    let mut l: List<{ v: u8 | v < 3 }> = List::new();
    reset(&mut l);
}
// error: can't prove `v < 3` of what `reset` may write behind argument `a`: `T: Mk` can make or change a value of it
