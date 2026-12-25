//! Heaps: priority queues that give back the value of least priority first.

use core::fmt::{Debug, Write};
use core::iter::FromIterator;
use core::slice::Iter;

use crate::list::List;

/// Values of type `V`, each with a priority of type `P`, given back least
/// priority first: `push(p, v)` puts one in, and `pop()` takes out a pair
/// whose `p` is no greater than any other's. Only priorities are compared,
/// so a value needn't be `Ord`, and two may have the same priority: which
/// of those comes out first isn't said.
///
/// ```
/// use alloc::heap::Heap;
///
/// let mut h = Heap::new();
/// h.push(3u8, "c");
/// h.push(1, "a");
/// h.push(2, "b");
/// assert_eq(&h.pop(), &Some((1, "a")));
/// assert_eq(&h.pop(), &Some((2, "b")));
/// ```
///
/// Its pairs are a list in which each one's parent, the pair at `(i - 1) /
/// 2`, has a priority no greater than its own, so the least is at the
/// front: a binary heap. `push` and `pop` restore that by moving one pair
/// up or down the tree, so each takes time logarithmic in how many it
/// holds.
#[derive(
    Discard where P: Discard, V: Discard,
    Send where P: Send, V: Send,
    Sync where P: Sync, V: Sync,
)]
export struct Heap<P, V> { items: List<(P, V)> }

impl<P, V> Heap<P, V> {
    /// An empty heap. It allocates nothing until something's pushed.
    export fn new() -> { h: Heap<P, V> | h.len() == 0 } ends { Heap { items: List::new() } }

    /// An empty heap with room for `cap` pairs before it grows.
    #[blame_caller]
    export fn with_capacity(cap: usize) -> { h: Heap<P, V> | h.len() == 0 && h.capacity() == cap }
    with alloc ends
    { Heap { items: List::with_capacity(cap) } }

    /// How many pairs it holds.
    #[measure]
    export fn len(&self) -> usize { self.items.len() }

    /// Does it hold none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// How many pairs it has room for before it grows.
    #[measure]
    export fn capacity(&self) -> usize { self.items.capacity() }

    /// The pair of least priority, which `pop` would take out, or `None` if
    /// it's empty.
    export fn peek(&self) -> Option<(&P, &V)> ends {
        match self.items.first() {
            Some(pv) => Some((&pv.0, &pv.1)),
            None => None,
        }
    }

    /// Its pairs, in no particular order.
    export fn iter(&self) -> { it: Iter<(P, V)> | it.len() == self.len() } ends {
        self.items.iter()
    }

    /// Its pairs, in no particular order, as a list.
    export fn into_list(self) -> { l: List<(P, V)> | l.len() == self.len() } ends {
        let Heap { items } = self;
        items
    }

    /// Gives each pair, in no particular order, to `f`, and then its buffer
    /// back.
    export fn free_with<F: FnMut((P, V)) + Discard>(self, f: F) with F::e {
        let Heap { items } = self;
        items.free_with(f)
    }
}

impl<P: Ord, V> Heap<P, V> {
    /// A heap of the pairs in `items`, in time linear in how many there
    /// are.
    export fn from_list(items: List<(P, V)>) -> { h: Heap<P, V> | h.len() == items.len() } {
        let mut h = Heap { items };
        let mut i = h.items.len() / 2;
        while i > 0 invariant i <= h.items.len() {
            i = i - 1;
            h.down(i);
        }
        h
    }

    /// Puts `v` in, with priority `p`. When there's no room, its list
    /// doubles its buffer, so it allocates only then.
    #[blame_caller]
    export fn push(&mut self, p: P, v: V)
    with alloc if self.len() == self.capacity()
    ensures
        self.len() == old(self.len()) + 1,
        self.capacity() >= old(self.capacity()),
    {
        self.items.push((p, v));
        self.up(self.items.len() - 1);
    }

    /// Takes out a pair of least priority, or gives `None` if it's empty.
    export fn pop(&mut self) -> { r: Option<(P, V)> | r.is_some() == (old(self.len()) > 0) }
    ensures
        self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0),
        self.capacity() == old(self.capacity()),
    {
        let n = self.items.len();
        if n == 0 {
            return None;
        }
        self.items.swap(0, n - 1);
        let least = self.items.pop();
        self.down(0);
        least
    }

    /// Its pairs, least priority first, as a list.
    #[blame_caller]
    export fn into_sorted(self) -> { l: List<(P, V)> | l.len() == self.len() } with alloc {
        let n = self.len();
        let mut h = self;
        let mut sorted = List::with_capacity(n);
        while let Some(pv) = h.pop() invariant sorted.len() + h.len() == n {
            sorted.push(pv);
        }
        // `h` is empty now, which the checker knows, so it's dropped by the
        // impl for an empty heap below, whatever `P` and `V` are.
        sorted
    }

    /// Moves the pair at `i` towards the front, past each parent of greater
    /// priority.
    fn up(&mut self, i: { i: usize | i < self.len() })
    with {}
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        let mut i = i;
        while i > 0 invariant i < self.items.len() && self.capacity() == old(self.capacity()) {
            let parent = (i - 1) / 2;
            if self.items[i].0 < self.items[parent].0 {
                self.items.swap(i, parent);
                i = parent;
            } else {
                break;
            }
        }
    }

    /// Moves the pair at `i` towards the back, past each child of less
    /// priority.
    fn down(&mut self, i: usize)
    with {}
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        let n = self.items.len();
        let mut i = i;
        // The children of `i` are at `2 * i + 1` and `2 * i + 2`: `i < n /
        // 2` says the first is there.
        while i < n / 2 invariant n == self.items.len() && self.capacity() == old(self.capacity()) {
            let left = 2 * i + 1;
            let right = left + 1;
            let child = if right < n && self.items[right].0 < self.items[left].0 {
                right
            } else {
                left
            };
            if self.items[child].0 < self.items[i].0 {
                self.items.swap(i, child);
                i = child;
            } else {
                break;
            }
        }
    }
}

impl<P: Discard, V: Discard> Heap<P, V> {
    /// Throws all its pairs away, keeping the buffer for more.
    export fn clear(&mut self)
    ends
    ensures
        self.len() == 0,
        self.capacity() == old(self.capacity()),
    { self.items.clear() }
}

/// One that's empty holds no pairs, whatever they'd be: dropping it only
/// gives its list's buffer back. So a heap of values that aren't `Discard`
/// may be dropped once it's known to be empty, as `pop` giving `None` says.
impl<P, V> Discard for { h: Heap<P, V> | h.len() == 0 } {
    fn discard(self) {
        let Heap { items: _empty } = self;
    }
}

/// A heap of an iterator's pairs: what `it.collect()` makes, where it's a
/// heap.
impl<P: Ord, V> FromIterator for Heap<P, V> {
    type Item = (P, V);
    effect e = alloc;

    fn empty() -> Heap<P, V> ends { Heap::new() }

    #[blame_caller]
    fn push(&mut self, x: (P, V)) with alloc {
        let (p, v) = x;
        self.push(p, v)
    }
}

/// Its pairs, in the order its list holds them, least first, the rest in
/// no particular order: `[(1, 'a'), (3, 'c'), (2, 'b')]`.
impl<P: Debug, V: Debug> Debug for Heap<P, V> {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        Debug::fmt(&self.items, w)
    }
}
