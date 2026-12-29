// The same through another function, which is given what comes back to it.
fn each<I: Iterator<Item: Discard> + Discard>(i: I) -> impl Iterator<Item: Discard> + Discard {
    i.map(|x| Some(x))
}

fn f() -> impl Iterator<Item: Discard> + Discard { each((0..3usize).map(|_i| g().next())) }

fn g() -> impl Iterator<Item: Discard> + Discard { each((0..3usize).map(|_i| f().next())) }

fn main() {
    let _n = f().count();
}
// error: the `Item` of what `f` returns would be made of itself: it's `<impl Iterator<Item: Discard> + Discard as Iterator>::Item`, of what `each` returns
