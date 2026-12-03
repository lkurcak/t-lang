// A result framed by the type it writes (docs/109-what-a-lend-keeps.md),
// whose type parameter has a bound that only looks at values, as `Ord`
// does: its methods take a `K` or a `&K` and give back nothing of `K`, so
// code generic in `K` can't make a `&mut` into anything with it, and the
// result's writes go only to places of its type, as when `K` has no bound
// (retrospective 23; it was refused, "the borrow it's lent can outlive the
// call").
use alloc::boxed::Box;
use alloc::list::List;

#[derive(Discard where K: Discard)]
struct Node<K> { first: Option<Box<Node<K>>>, keys: List<K> }

/// The child before key `i`, or the first: the node's keys stay as many.
fn child<K: Ord>(n: &mut Node<K>, i: { i: usize | i < n.keys.len() }) -> &mut Option<Box<Node<K>>>
with {}
ensures
    n.keys.len() == old(n.keys.len()),
{
    if n.keys[i] < n.keys[0] {
        return &mut n.first;
    }
    &mut n.first
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut n: Node<u8> = Node { first: None, keys: List::new() };
    n.keys.push(4);
    n.keys.push(2);
    let c = child(&mut n, 1);
    *c = Some(Box::new(Node { first: None, keys: List::new() }));
    // Known still: the keys are two.
    out.line(&n.keys[1])?; // expect: 2
    Ok(())
}
