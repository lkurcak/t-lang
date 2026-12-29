// The type `f` returns holds only a closure, and what that gives is an
// `Option` of what it gives: no finite type is. It stopped `t build`.
fn f() -> impl Iterator<Item: Discard> + Discard { (0..3usize).map(|_i| f().next()) }

fn main() {
    let _n = f().count();
}
// error: the `Item` of what `f` returns would be made of itself: it's `Option<<impl Iterator<Item: Discard> + Discard as Iterator>::Item>`
