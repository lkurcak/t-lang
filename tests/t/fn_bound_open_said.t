// A function that says its effects with `F::e` says what `F`'s bound says
// calls of it may do, decided where it's called: by `outer`'s `G`, which
// may allocate, so every copy of `inner`, even the one for `main`'s
// closure that does nothing, says it may allocate, and `h` does. The same
// written `<F as FnOnce>::e`, of a bound that says `with alloc`, and of a
// `where` clause's subject (lemma O2 of docs/104-open-fn-bounds.md; until
// 0.112.1 monomorphisation worked each out again at the copy's closure,
// which said none: retrospective 21).
use alloc::boxed::Box;

fn allocates() with alloc {
    let _b = Box::new(1u8);
}

fn inner<F: Fn() + Discard>(_f: F, h: fn() with F::e) with F::e { h() }

fn qualified<F: Fn() + Discard>(_f: F, h: fn() with <F as FnOnce>::e) with <F as FnOnce>::e { h() }

fn closed<F: Fn() with alloc + Discard>(_f: F, h: fn() with F::e) with F::e { h() }

fn each<I: Iterator + Discard>(_it: I, h: fn() with I::Item::e) with I::Item::e
where
    I::Item: Fn() + Discard,
{
    h()
}

fn outer<G: Fn() with alloc + Discard, K: Fn() with alloc + Discard>(g: G, k: K) with alloc {
    inner(g, allocates);
    qualified(k, allocates);
}

fn nothing() with {} {}

fn by_item<J: Iterator + Discard>(j: J) with alloc where J::Item: Fn() with alloc + Discard {
    each(j, allocates)
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    outer(|| {}, || {});
    closed(|| {}, allocates);
    let fs: [fn(); 1] = [nothing];
    by_item(fs.into_iter());
    out.line(&1u8)?; // expect: 1
    Ok(())
}
