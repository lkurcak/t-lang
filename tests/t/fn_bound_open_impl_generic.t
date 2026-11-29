// An impl's open bound in generic code: what calls of `G` do is at most
// what `G`'s bound says, so a function that says `with G::e`, or `with
// alloc` for `G: Fn() with alloc`, may call the impl's methods; and a
// function that does nothing fits where calls of `G` are what it's typed
// by (lemma O6 of docs/104-open-fn-bounds.md).
use alloc::boxed::Box;

#[derive(Discard where F: Discard)]
struct FromFn<F> { f: F }

impl<T, F: FnMut() -> Option<T>> Iterator for FromFn<F> {
    type Item = T;
    effect e = F::e;

    fn next(&mut self) -> Option<T> with F::e { (self.f)() }
}

fn count<G: FnMut() -> Option<u8> + Discard>(g: G) -> u8 with G::e {
    let mut n = 0u8;
    let mut it = FromFn { f: g };
    while let Some(_) = it.next() {
        n = core::num::wrapping_add(n, 1);
    }
    n
}

#[derive(Discard where F: Discard)]
struct S<F> { f: F }

impl<F: Fn() -> u8 + Discard> S<F> {
    fn twice(&self, h: fn() -> u8 with F::e) -> u8 with F::e { core::num::wrapping_add((self.f)(), h()) }
}

fn three() -> u8 with {} { 3 }

fn boxed<G: Fn() -> u8 with alloc + Discard>(g: G) -> u8 with alloc { S { f: g }.twice(three) }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut k = 0u8;
    out.line(&count(|| if k < 3 {
        k = k + 1;
        Some(k)
    } else {
        None
    }))?; // expect: 3
    out.line(&boxed(|| *Box::new(4u8)))?; // expect: 7
    let s = S { f: || 1u8 };
    out.line(&s.twice(three))?; // expect: 4
    Ok(())
}
