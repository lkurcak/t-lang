// What `f` returns holds what `f` returns at another type, a closure made
// in it, whose type is one of `G`: a bigger one each time round, so what
// follows them must not wait to have seen one already. It says its effects:
// where they're worked out, the bigger types are found first.
trait Val {}
impl Val for u64 {}
impl<T: Val> Val for Option<T> {}

fn f<G: Fn(u64) -> u64 + Discard>(n: u64, g: G) -> impl Val + Discard with G::e {
    if g(n) == 0 { None } else { Some(f(n, |q: u64| q)) }
}

fn main() {
    let _v = f(2, |q: u64| q);
}
// error: the type `f` returns would contain itself: what it returns holds what it returns
