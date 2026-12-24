// `name` moves a field out of a struct that has one it can't see: out of
// the field alone if the struct is `Discard`, or else it takes the struct
// whole. That's whether `call` is, which is how `call` holds `name`, which
// is what `name` captures. No order works them out, and both are refused
// (docs/06c-closures.md, L4), told as they would be had `name` taken the
// struct whole, with `call`'s type in its own.
use alloc::boxed::Box;

mod kept {
    #[derive(Discard)]
    pub struct Kept<T> { pub name: alloc::boxed::Box<u64>, pub extra: Option<T>, hidden: u8 }

    pub fn new<T>(n: u64) -> Kept<T> with alloc {
        Kept { name: alloc::boxed::Box::new(n), extra: None, hidden: 0 }
    }
}

fn main() with alloc {
    let mut k = kept::new(5);
    let name = move || *k.name;
    let call = || name();
    k.extra = Some(call);
}
// error: this closure's type would have itself in it: it captures `name`, of type `{closure}`, and that closure's type has this one in it
