// A bound whose method gives back a `&mut` of its type, from any place, as
// `Pick`'s does (docs/59-lends.md): code generic in `K` can make a `&mut K`
// of a place that isn't one, so what the result can write isn't framed by
// its type, though a bound that only looks at values, as `Ord`, is
// (`framed_consumer_bound.t`).
use alloc::boxed::Box;
use alloc::list::List;

trait Pick {
    fn pick(n: &mut usize) -> &mut Self;
}

#[derive(Discard where K: Discard)]
struct Node<K> { first: Option<Box<Node<K>>>, keys: List<K> }

fn child<K: Pick>(n: &mut Node<K>) -> &mut Option<Box<Node<K>>>
with {}
ensures
    n.keys.len() == old(n.keys.len()),
{ &mut n.first }

fn main() {}
// error: `ensures` can't name `n.keys.len()` at return: the result can write values of `Option<Box<Node<K>>>` through what `n` lends it, until that borrow ends, and `K` is bound by `Pick`, which isn't known to only look at values
