// An impl is copied for each type it's used at, not for each use: so its
// open bound's calls are what calls of the type do, `<G as FnOnce>::e`
// at a type parameter `G`, which `G`'s own bound, or `mid`'s effect
// parameter `G::e`, says only the most of. `mid`'s `h` may do more than
// the closure `main` gives does, so it can't be given where calls of `G`
// are what it's typed by: the copy of `run` for that closure would run an
// allocation it says it doesn't (lemma O6 of docs/104-open-fn-bounds.md;
// until 0.112.1 `S<G>`'s `e` was `mid`'s `G::e`: retrospective 21).
use alloc::boxed::Box;

fn allocates() with alloc {
    let _b = Box::new(1u8);
}

#[derive(Discard where F: Discard)]
struct S<F> { f: F }

trait Go {
    effect e;
    fn id(&self) -> u8;
}

impl<F: Fn() + Discard> Go for S<F> {
    effect e = F::e;
    fn id(&self) -> u8 { 0 }
}

fn run<T: Go>(_t: &T, h: fn() with T::e) { h() }

fn mid<G: Fn() + Discard>(g: G, h: fn() with G::e) {
    let s = S { f: g };
    run(&s, h)
}

fn outer<K: Fn() with alloc + Discard>(k: K) { mid(k, allocates) }

fn main() with alloc { outer(|| {}); }
// error: expected `fn() -> () with <G as FnOnce>::e`, found `fn() -> () with G::e`; `<G as FnOnce>::e` is what calls of `G` do, which may be less than its bound says they may do
