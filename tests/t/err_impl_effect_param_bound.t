// An impl's effect parameter that only an `Fn` bound would decide is
// refused: the impl is copied for each type, and at a type parameter its
// bound says only the most its calls may do (lemma O6 of
// docs/104-open-fn-bounds.md). An open bound says it: `F::e`.
#[derive(Discard where F: Discard)]
struct Wrap<F> { f: F }

impl<effect f, F: Fn(i64) -> i64 with f + Discard> Wrap<F> {
    fn run(&self, x: i64) -> i64 with f { (self.f)(x) }
}

fn main() {}
// error: effect parameter `f` isn't in `Wrap<F>`, so nothing says what it is where the impl is used; to leave what calls of `F` do open, take out `f` and the `with` of `F`'s bound, and say `F::e`
