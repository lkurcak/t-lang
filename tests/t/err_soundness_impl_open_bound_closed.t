// An inherent impl's open bound, at a type parameter whose bound says it
// may allocate: what calls of `G` do may be none, as they are for the
// closure `main` gives, whose copy of `conv` is the one there is for its
// type. So `allocates` can't be given as a function that does what calls
// of `G` do (lemma O6 of docs/104-open-fn-bounds.md; retrospective 21).
use alloc::boxed::Box;

fn allocates() with alloc {
    let _b = Box::new(1u8);
}

#[derive(Discard where F: Discard)]
struct S<F> { f: F }

impl<F: Fn() + Discard> S<F> {
    fn conv(&self, h: fn() with F::e) { h() }
}

fn outer<G: Fn() with alloc + Discard>(g: G) {
    let s = S { f: g };
    s.conv(allocates);
}

fn main() with alloc { outer(|| {}); }
// error: expected `fn() -> () with <G as FnOnce>::e`, found `fn() -> () with alloc`
