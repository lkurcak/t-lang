//! Ordered maps: keys, each with a value, kept in the keys' order.
//!
//! A map is a B-tree. Each node holds up to `CAP` keys, in order, each
//! with its value, and, but in a leaf, a child before its first key and
//! one after each, which holds the keys between that key and the next.
//! Every leaf is as deep as every other, and every node but the root holds
//! at least `MIN` keys, so a map of `n` keys is less than `log₆(n) + 2`
//! nodes deep, and finding a key looks at that many. `insert` splits a full
//! node in two on its way down, and `remove` gives a node of `MIN` keys one
//! more, from a sibling or by joining two, on its way down, so each goes
//! down the tree once.
//!
//! None of it is `unsafe`. What T can't state is the tree's shape: that
//! every leaf is as deep, so that two siblings are both leaves or neither,
//! and that each node is full enough. The code keeps it, and where it
//! counts on it, it checks, and does something that keeps every key and
//! value in the map if the check fails: on a path the shape rules out, it
//! never drops one, panics or loops forever, and taking a key out
//! never allocates.

use core::cmp::Ordering;
use core::fmt::{Debug, Write};
use core::iter::FromIterator;
use core::mem::replace;
use core::num::greatest;

use crate::boxed::Box;
use crate::list::List;
use crate::raw::out_of_memory;
use crate::string::String;

/// The most keys a node holds: a full one splits into two of `MIN` keys,
/// and the one between them, which goes up.
const CAP: usize = 11;

/// The fewest keys a node but the root holds.
const MIN: usize = 5;

/// How deep an iterator can go: deeper than any map that fits in memory
/// is, as each level has at least six times as many nodes as the one
/// above it.
const DEPTH: usize = 32;

/// What a map's keys can be looked up by: `&k` for a key `k`, and a
/// `&str` for a map of `String`s. A probe must compare with keys as the
/// key it stands for does. Nothing checks this, and nothing relies on it
/// to be sound: one that doesn't only finds the wrong keys.
export trait Probe: Copy {
    /// The keys it's a probe for.
    type Key;

    /// How the key it stands for compares with `key`.
    fn cmp(self, key: &Self::Key) -> Ordering;
}

impl<'a, K: Ord> Probe for &'a K {
    type Key = K;

    fn cmp(self, key: &K) -> Ordering ends { Ord::cmp(self, key) }
}

impl<'a> Probe for &'a str {
    type Key = String;

    fn cmp(self, key: &String) -> Ordering { Ord::cmp(self, key.as_str()) }
}

/// A key, its value, and the child after it, which holds the keys between
/// it and the next one. A leaf's pairs have none.
#[derive(
    Discard where K: Discard, V: Discard,
    Send where K: Send, V: Send,
    Sync where K: Sync, V: Sync,
)]
struct Pair<K, V> { key: K, value: V, right: Option<Box<Node<K, V>>> }

/// A node of the tree: its pairs, in their keys' order, and the child
/// before the first, which a leaf hasn't. Child `0` is `first`, and child
/// `i + 1` is pair `i`'s `right`, so a node has one child more than pairs,
/// or none. Its list is made with room for `CAP` pairs, so that joining two
/// nodes, or moving a pair from one to another, doesn't allocate.
#[derive(
    Discard where K: Discard, V: Discard,
    Send where K: Send, V: Send,
    Sync where K: Sync, V: Sync,
)]
struct Node<K, V> { first: Option<Box<Node<K, V>>>, pairs: List<Pair<K, V>> }

impl<K, V> Node<K, V> {
    /// A node of no pairs, with room for `CAP`, whose first child is
    /// `first`.
    fn new(first: Option<Box<Node<K, V>>>) -> Node<K, V> with alloc ends {
        Node { first, pairs: List::with_capacity(CAP) }
    }
}

/// Keys of type `K`, each with a value of type `V`, in the keys' order.
///
/// It's `Discard` if its keys and values are: dropping it drops each.
/// One whose keys or values aren't is used up by `free_with`.
///
/// ```
/// use alloc::map::Map;
/// use alloc::string::String;
///
/// let mut ages = Map::new();
/// ages.insert(String::from("grace"), 45u8);
/// ages.insert(String::from("ada"), 36);
/// assert_eq(&ages.get("ada"), &Some(&36));
/// // In the keys' order.
/// for (name, age) in &ages {
///     assert(name.as_str() == "ada" || *age == 45);
/// }
/// ```
#[derive(
    Discard where K: Discard, V: Discard,
    Send where K: Send, V: Send,
    Sync where K: Sync, V: Sync,
)]
export struct Map<K, V> { root: Option<Box<Node<K, V>>>, len: usize }

impl<K, V> Map<K, V> {
    /// An empty map. It allocates nothing until a key's put in.
    export fn new() -> { m: Map<K, V> | m.len() == 0 } ends { Map { root: None, len: 0 } }

    /// How many keys it has.
    #[measure]
    export fn len(&self) -> usize { self.len }

    /// Has it none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// The value of the key `p` stands for, if it's there.
    ///
    /// ```
    /// use alloc::map::Map;
    /// use alloc::string::String;
    ///
    /// let mut ages: Map<String, u8> = Map::new();
    /// ages.insert(String::from("ada"), 36);
    /// // A `&str` finds a `String`.
    /// assert_eq(&ages.get("ada"), &Some(&36));
    /// assert_eq(&ages.get("bob"), &None);
    /// ```
    export fn get<P: Probe<Key = K>>(&self, p: P) -> Option<&V> {
        match self.get_key_value(p) {
            Some((_, v)) => Some(v),
            None => None,
        }
    }

    /// The key `p` stands for, as the map has it, and its value, if it's
    /// there.
    export fn get_key_value<P: Probe<Key = K>>(&self, p: P) -> Option<(&K, &V)> {
        let mut node = match &self.root {
            Some(b) => &**b,
            None => return None,
        };
        loop {
            let pairs = node.pairs.as_slice();
            match find(pairs, p) {
                Ok(i) => return Some((&pairs[i].key, &pairs[i].value)),
                Err(i) => match child(node, i) {
                    Some(c) => node = c,
                    None => return None,
                },
            }
        }
    }

    /// The value of the key `p` stands for, to change, if it's there.
    ///
    /// ```
    /// use alloc::map::Map;
    ///
    /// let mut m = Map::new();
    /// m.insert("a", 1u8);
    /// if let Some(v) = m.get_mut(&"a") {
    ///     *v = 9;
    /// }
    /// assert_eq(&m.get(&"a"), &Some(&9));
    /// ```
    export fn get_mut<P: Probe<Key = K>>(&mut self, p: P) -> Option<&mut V> {
        let mut node = match &mut self.root {
            Some(b) => &mut **b,
            None => return None,
        };
        loop {
            match find(node.pairs.as_slice(), p) {
                Ok(i) => return Some(&mut node.pairs.index_mut(i).value),
                Err(i) => match slot(node, i) {
                    Some(c) => node = &mut **c,
                    None => return None,
                },
            }
        }
    }

    /// Is the key `p` stands for there?
    export fn contains_key<P: Probe<Key = K>>(&self, p: P) -> bool { self.get(p).is_some() }

    /// Takes the key `p` stands for out, with its value, if it's there.
    export fn remove_entry<P: Probe<Key = K>>(&mut self, p: P) -> Option<(K, V)> {
        self.take(Seek::Key(p))
    }

    /// The least key and its value, if it has any.
    export fn first_key_value(&self) -> Option<(&K, &V)> {
        let mut node = match &self.root {
            Some(b) => &**b,
            None => return None,
        };
        loop {
            match &node.first {
                Some(c) => node = &**c,
                None => {
                    return match node.pairs.first() {
                        Some(p) => Some((&p.key, &p.value)),
                        None => None,
                    };
                },
            }
        }
    }

    /// The greatest key and its value, if it has any.
    export fn last_key_value(&self) -> Option<(&K, &V)> {
        let mut node = match &self.root {
            Some(b) => &**b,
            None => return None,
        };
        loop {
            match child(node, node.pairs.len()) {
                Some(c) => node = c,
                None => {
                    return match node.pairs.last() {
                        Some(p) => Some((&p.key, &p.value)),
                        None => None,
                    };
                },
            }
        }
    }

    /// Each key and its value, in the keys' order.
    ///
    /// ```
    /// use alloc::map::Map;
    ///
    /// let mut m = Map::new();
    /// m.insert(2u8, 'b');
    /// m.insert(1, 'a');
    /// let mut pairs = m.iter();
    /// assert_eq(&pairs.next(), &Some((&1, &'a')));
    /// assert_eq(&pairs.next(), &Some((&2, &'b')));
    /// ```
    export fn iter(&self) -> { it: Iter<K, V> | it.most() == self.len() } {
        let mut it = Iter { stack: [None; DEPTH], depth: 0, left: self.len };
        match &self.root {
            Some(b) => it.down(&**b),
            None => {},
        }
        it
    }

    /// Each key and its value, to change, in the keys' order.
    export fn iter_mut(&mut self) -> { it: IterMut<K, V> | it.most() == old(self.len()) }
    ensures
        self.len() == old(self.len()),
    {
        let mut it = IterMut { stack: core::array::from_fn(|_| None), depth: 0, left: self.len };
        match &mut self.root {
            Some(b) => it.down(&mut **b),
            None => {},
        }
        it
    }

    /// Each value, to change, in its key's order.
    export fn values_mut(&mut self) -> { it: ValuesMut<K, V> | it.most() == old(self.len()) }
    ensures
        self.len() == old(self.len()),
    { ValuesMut { iter: self.iter_mut() } }

    /// Each key, in order.
    export fn keys(&self) -> { it: Keys<K, V> | it.most() == self.len() } {
        Keys { iter: self.iter() }
    }

    /// Each value, in its key's order.
    export fn values(&self) -> { it: Values<K, V> | it.most() == self.len() } {
        Values { iter: self.iter() }
    }

    /// Gives each key and its value, in the keys' order, to `f`, using the
    /// map up: for one whose keys or values aren't `Discard`.
    export fn free_with<F: FnMut((K, V)) + Discard>(self, mut f: F) with F::e {
        let Map { root, len: _ } = self;
        match root {
            Some(b) => free(*b, &mut f),
            None => {},
        }
    }

    /// Takes out the pair `seek` says, if it's there, and then lets a root
    /// of no pairs give way to its child.
    fn take<P: Probe<Key = K>>(&mut self, seek: Seek<P>) -> Option<(K, V)> with {} {
        let got = match &mut self.root {
            Some(b) => take(&mut **b, seek),
            None => None,
        };
        match &mut self.root {
            Some(b) => shrink(&mut **b),
            None => {},
        }
        if got.is_some() && self.len > 0 {
            self.len = self.len - 1;
        }
        got
    }
}

impl<K: Ord, V> Map<K, V> {
    /// Takes the least key out, with its value, if it has any.
    export fn pop_first(&mut self) -> Option<(K, V)> { self.take(Seek::<&K>::First) }

    /// Takes the greatest key out, with its value, if it has any.
    export fn pop_last(&mut self) -> Option<(K, V)> { self.take(Seek::<&K>::Last) }
}

impl<K: Ord + Discard, V> Map<K, V> {
    /// Gives the key `key` the value `value`, and returns the value it had,
    /// if it had one. The key that was there stays, and `key` is thrown
    /// away.
    ///
    /// ```
    /// use alloc::map::Map;
    ///
    /// let mut m = Map::new();
    /// assert_eq(&m.insert(1u8, 'a'), &None);
    /// assert_eq(&m.insert(1, 'b'), &Some('a'));
    /// assert_eq(&m.get(&1), &Some(&'b'));
    /// ```
    export fn insert(&mut self, key: K, value: V) -> Option<V> with alloc {
        match put(&mut self.root, &mut self.len, key, || value) {
            Placed::Was(v, make) => Some(replace(v, make())),
            Placed::Put(_) => None,
        }
    }

    /// The key `key`, to find its value, or put one in: `*m.entry(k)
    /// .or_insert(0) += 1` counts `k`.
    ///
    /// ```
    /// use alloc::map::Map;
    ///
    /// let mut counts = Map::new();
    /// for w in "a b a".split(' ') {
    ///     let n = counts.entry(w).or_insert(0u32);
    ///     *n = checked_add(*n, 1).unwrap();
    /// }
    /// assert_eq(&counts.get(&"a"), &Some(&2));
    /// ```
    export fn entry(&mut self, key: K) -> Entry<K, V> ends { Entry { map: self, key } }
}

impl<K: Ord + Discard, V: Discard> Map<K, V> {
    /// Takes the key `p` stands for out, and returns its value, if it's
    /// there.
    ///
    /// ```
    /// use alloc::map::Map;
    ///
    /// let mut m = Map::new();
    /// m.insert(1u8, 'a');
    /// assert_eq(&m.remove(&1), &Some('a'));
    /// assert_eq(&m.remove(&1), &None);
    /// ```
    export fn remove<P: Probe<Key = K>>(&mut self, p: P) -> Option<V> {
        match self.remove_entry(p) {
            Some((_, value)) => Some(value),
            None => None,
        }
    }
}

/// A map of an iterator's keys and values: what `it.collect()` makes, where
/// it's a map. A key given again gets the value given later, as `insert`
/// gives it.
impl<K: Ord + Discard, V: Discard> FromIterator for Map<K, V> {
    type Item = (K, V);
    effect e = alloc;

    fn empty() -> Map<K, V> ends { Map::new() }

    fn push(&mut self, x: (K, V)) with alloc {
        let (key, value) = x;
        let _ = self.insert(key, value);
    }
}

/// A key and the map it's for, from `Map::entry`, to find the key's value
/// or put one in.
#[derive(Discard where K: Discard)]
export struct Entry<'a, K, V> { map: &'a mut Map<K, V>, key: K }

impl<'a, K: Ord + Discard, V> Entry<'a, K, V> {
    /// The key.
    export fn key(&self) -> &K ends { &self.key }

    /// The key's value, to change: the one it has, or else `make()`, put
    /// in with it. `make` is called only if the key has no value.
    export fn or_insert_with<F: FnOnce() -> V + Discard>(self, make: F) -> &'a mut V
    with {alloc, F::e}
    {
        let Entry { map, key } = self;
        match put(&mut map.root, &mut map.len, key, make) {
            Placed::Was(v, _make) => v,
            Placed::Put(v) => v,
        }
    }
}

impl<'a, K: Ord + Discard, V: Discard> Entry<'a, K, V> {
    /// The key's value, to change: the one it has, or else `value`, put in
    /// with it.
    export fn or_insert(self, value: V) -> &'a mut V with alloc { self.or_insert_with(|| value) }
}

/// Where a key's value is, from `put`: `Was(v, make)`, if the key was
/// there, `v` being its value, or `Put(v)`, if it wasn't, `v` being what
/// `make()` gave, put in with it.
enum Placed<'a, V, F> { Was(&'a mut V, F), Put(&'a mut V) }

/// Finds `key`'s value in the tree under `root`, and puts it in, with
/// `make()` as its value, if it isn't there. It goes down the tree once,
/// splitting each full node it would go down into first, so a node it
/// puts a pair in has room. `len` counts what's put in.
fn put<'a, K: Ord + Discard, V, F: FnOnce() -> V>(
    root: &'a mut Option<Box<Node<K, V>>>,
    len: &mut usize,
    key: K,
    make: F,
) -> Placed<'a, V, F> with {alloc, F::e} {
    // A full root splits under a new one, which is how the tree grows.
    let full = match &*root {
        Some(b) => b.pairs.len() >= CAP,
        None => false,
    };
    if full {
        let mut top = Node::new(root.take());
        // One of more than `CAP`, which the shape rules out, doesn't
        // split, and leaves a root of no pairs, which `shrink` takes away.
        split(&mut top, 0);
        none(replace(root, Some(Box::new(top))));
    }
    let mut node = made(root);
    loop {
        match find(node.pairs.as_slice(), &key) {
            Ok(i) => {
                // Dropped before its value is lent out, not after: a
                // `discard` of it can't then reach the value.
                key.discard();
                return Placed::Was(&mut node.pairs.index_mut(i).value, make);
            },
            Err(i) => {
                if child(node, i).is_none() {
                    // A leaf, which has room. A map as big as a `usize`
                    // can count can't count one more key.
                    if *len == greatest() {
                        out_of_memory();
                    }
                    *len = *len + 1;
                    node.pairs.insert(i, Pair { key, value: make(), right: None });
                    return Placed::Put(&mut node.pairs.index_mut(i).value);
                }
                // The key that comes up from a split may be `key`, so look
                // again. One that doesn't split, of more than `CAP`, which
                // the shape rules out, is gone into as it is.
                if fill(child(node, i)) >= CAP && split(node, i) {
                    continue;
                }
                node = made(slot(node, i));
            },
        }
    }
}

/// The node at `s`, made, with no pairs, if there's none: the root of an
/// empty map. `put` goes down only to a child it's seen, so that's the
/// only node it makes here.
fn made<'a, K, V>(s: &'a mut Option<Box<Node<K, V>>>) -> &'a mut Node<K, V> with alloc {
    match s {
        Some(b) => &mut **b,
        None => {
            none(replace(s, Some(Box::new(Node::new(None)))));
            made(s)
        },
    }
}

/// Splits child `i` of `x`, if it's full: its last `MIN` pairs go to a new
/// node after it, and the pair before them up into `x`, between the two.
/// Says if it did.
fn split<K, V>(x: &mut Node<K, V>, i: { i: usize | i <= x.pairs.len() }) -> bool with alloc {
    let s = if i == 0 { &mut x.first } else { &mut x.pairs.index_mut(i - 1).right };
    match halve(s) {
        Some(p) => {
            x.pairs.insert(i, p);
            true
        },
        None => false,
    }
}

/// If `s` holds a full node, moves its last `MIN` pairs to a new node, and
/// gives back the pair before them, with the new node after it.
fn halve<K, V>(s: &mut Option<Box<Node<K, V>>>) -> Option<Pair<K, V>> with alloc {
    let c = match s {
        Some(c) => &mut **c,
        None => return None,
    };
    if c.pairs.len() != CAP {
        return None;
    }
    let mut after = List::with_capacity(CAP);
    let mut k: usize = 0;
    while k < MIN invariant k <= MIN && c.pairs.len() + k == CAP && after.len() == k {
        after.insert(0, c.pairs.pop().unwrap());
        k = k + 1;
    }
    let Pair { key, value, right } = c.pairs.pop().unwrap();
    let new = Node { first: right, pairs: after };
    Some(Pair { key, value, right: Some(Box::new(new)) })
}

/// What `take` looks for: the key a probe stands for, or the least or the
/// greatest.
#[derive(Copy, Discard)]
enum Seek<P> { Key(P), First, Last }

/// Takes the pair `seek` says out of the tree under `node`, if it's there,
/// which holds more than `MIN` pairs, or is the root, so it can give one
/// up. It goes down the tree once, giving each node of `MIN` pairs it
/// would go down into one more first, from a sibling, or by joining it to
/// one, so that it can give one up in turn.
fn take<K, V, P: Probe<Key = K>>(mut node: &mut Node<K, V>, seek: Seek<P>) -> Option<(K, V)>
with {}
{
    loop {
        match locate(node, seek) {
            Ok(i) => {
                // In a branch, the greatest pair before it, or the least
                // after it, takes its place, from a child that can give
                // one up.
                if fill(child(node, i)) > MIN {
                    let got = if i == 0 {
                        take_in(&mut node.first, Seek::<P>::Last)
                    } else {
                        take_in(&mut node.pairs.index_mut(i - 1).right, Seek::<P>::Last)
                    };
                    match got {
                        Some((key, value)) => return Some(swap(
                            node.pairs.index_mut(i),
                            key,
                            value,
                        )),
                        None => {},
                    }
                }
                if fill(child(node, i + 1)) > MIN {
                    let got = take_in(&mut node.pairs.index_mut(i).right, Seek::<P>::First);
                    match got {
                        Some((key, value)) => return Some(swap(
                            node.pairs.index_mut(i),
                            key,
                            value,
                        )),
                        None => {},
                    }
                }
                // Neither can: join them, with the pair between them, and
                // look again.
                if join(node, i) {
                    continue;
                }
                // A leaf's pair, which has no children around it.
                let Pair { key, value, right } = node.pairs.remove(i);
                match right {
                    None => {},
                    Some(sub) => keep(node, sub),
                }
                return Some((key, value));
            },
            Err(i) => {
                if child(node, i).is_none() {
                    return None;
                }
                let j = give(node, i);
                node = match child_mut(node, j) {
                    Some(c) => c,
                    None => return None,
                };
            },
        }
    }
}

/// `take`, from the node `s` holds, if it holds one.
fn take_in<K, V, P: Probe<Key = K>>(
    s: &mut Option<Box<Node<K, V>>>,
    seek: Seek<P>,
) -> Option<(K, V)> with {} {
    match s {
        Some(c) => take(&mut **c, seek),
        None => None,
    }
}

/// Where what `seek` says is in `node`: `Ok(i)` if it's pair `i`, else
/// `Err(i)`, if it's under child `i`, if anywhere. The least pair is in a
/// leaf, as is the greatest.
fn locate<K, V, P: Probe<Key = K>>(
    node: &Node<K, V>,
    seek: Seek<P>,
) -> Result<{ i: usize | i < node.pairs.len() }, { i: usize | i <= node.pairs.len() }> with {} {
    let n = node.pairs.len();
    match seek {
        Seek::Key(p) => match find(node.pairs.as_slice(), p) {
            Ok(i) => Ok(i),
            Err(i) => Err(i),
        },
        Seek::First => if n > 0 && child(node, 0).is_none() { Ok(0) } else { Err(0) },
        Seek::Last => if n > 0 && child(node, n).is_none() { Ok(n - 1) } else { Err(n) },
    }
}

/// Puts `key` and `value` in pair `p`, and returns what was there.
fn swap<K, V>(p: &mut Pair<K, V>, key: K, value: V) -> (K, V) with {} {
    (replace(&mut p.key, key), replace(&mut p.value, value))
}

/// Gives child `i` of `x` more than `MIN` pairs, if it has no more: one
/// from a sibling that has more, through the pair between them, or else
/// all of a sibling's, by joining the two. Returns where the child is
/// then, which is `i - 1` if it was joined to the one before it.
fn give<K, V>(x: &mut Node<K, V>, i: { i: usize | i <= x.pairs.len() }) -> usize with {} {
    let n = x.pairs.len();
    if fill(child(x, i)) > MIN {
        return i;
    }
    if i > 0 && fill(child(x, i - 1)) > MIN && from_before(x, i) {
        return i;
    }
    if i < n && fill(child(x, i + 1)) > MIN && from_after(x, i) {
        return i;
    }
    if i < n && join(x, i) {
        return i;
    }
    if i > 0 && join(x, i - 1) {
        return i - 1;
    }
    i
}

/// Moves the last pair of child `i - 1` of `x` up into pair `i - 1`'s
/// place, and what was there down to the front of child `i`, with the
/// child that was after the pair moved up as its first. Says if it did:
/// it doesn't if either child isn't there, child `i - 1` has no pairs, or
/// child `i` no room.
fn from_before<K, V>(x: &mut Node<K, V>, i: { i: usize | i > 0 && i <= x.pairs.len() }) -> bool
with {}
ensures
    x.pairs.len() == old(x.pairs.len()),
{
    let first = &mut x.first;
    let Some((before, from)) = x.pairs.as_mut_slice().split_at_mut(i - 1) else { return false };
    let left = if i == 1 { first } else { &mut before[i - 2].right };
    rotate_right(left, &mut from[0])
}

/// `from_before`, of the child `left` holds, and pair `p`, after it: the
/// last pair of `left`'s node moves up, in place of `p`'s key and value,
/// and those down to the front of the node after `p`.
fn rotate_right<K, V>(left: &mut Option<Box<Node<K, V>>>, p: &mut Pair<K, V>) -> bool with {} {
    let (Some(l), Some(r)) = (left, &mut p.right) else { return false };
    if l.pairs.len() == 0 || r.pairs.len() >= r.pairs.capacity() {
        return false;
    }
    let Pair { key, value, right } = l.pairs.pop().unwrap();
    let key = replace(&mut p.key, key);
    let value = replace(&mut p.value, value);
    let after = replace(&mut r.first, right);
    r.pairs.insert(0, Pair { key, value, right: after });
    true
}

/// Moves the first pair of child `i + 1` of `x` up into pair `i`'s place,
/// and what was there down to the end of child `i`, with the first child
/// of child `i + 1` after it. Says if it did: it doesn't if either child
/// isn't there, child `i + 1` has no pairs, or child `i` no room.
fn from_after<K, V>(x: &mut Node<K, V>, i: { i: usize | i < x.pairs.len() }) -> bool
with {}
ensures
    x.pairs.len() == old(x.pairs.len()),
{
    let first = &mut x.first;
    let Some((before, from)) = x.pairs.as_mut_slice().split_at_mut(i) else { return false };
    let left = if i == 0 { first } else { &mut before[i - 1].right };
    rotate_left(left, &mut from[0])
}

/// `from_after`, of the child `left` holds, and pair `p`, after it: the
/// first pair of the node after `p` moves up, in place of `p`'s key and
/// value, and those down to the end of `left`'s node.
fn rotate_left<K, V>(left: &mut Option<Box<Node<K, V>>>, p: &mut Pair<K, V>) -> bool with {} {
    let (Some(l), Some(r)) = (left, &mut p.right) else { return false };
    if r.pairs.len() == 0 || l.pairs.len() >= l.pairs.capacity() {
        return false;
    }
    let Pair { key, value, right } = r.pairs.remove(0);
    let after = replace(&mut r.first, right);
    let key = replace(&mut p.key, key);
    let value = replace(&mut p.value, value);
    l.pairs.push(Pair { key, value, right: after });
    true
}

/// Joins child `i` of `x`, pair `i` and child `i + 1` into child `i`, if
/// both children are there, each of at most `MIN` pairs, and child `i`
/// has room for all of them, which it has, as each node is made with room
/// for `CAP`. Says if it did.
fn join<K, V>(
    x: &mut Node<K, V>,
    i: { i: usize | i < x.pairs.len() },
) -> { r: bool | r == (x.pairs.len() + 1 == old(x.pairs.len())) }
with {}
ensures
    x.pairs.len() + 1 == old(x.pairs.len()) || x.pairs.len() == old(x.pairs.len()),
{
    let Pair { key, value, right } = x.pairs.remove(i);
    let r = match right {
        Some(r) => r,
        None => {
            x.pairs.insert(i, Pair { key, value, right: None });
            return false;
        },
    };
    let s = if i == 0 { &mut x.first } else { &mut x.pairs.index_mut(i - 1).right };
    match absorb(s, key, value, r) {
        Ok(()) => true,
        Err((key, value, r)) => {
            x.pairs.insert(i, Pair { key, value, right: Some(r) });
            false
        },
    }
}

/// Puts `key`, `value` and all of `r` at the end of the node `s` holds, `r`'s
/// first child after `key`, if it holds one, and each has at most `MIN`
/// pairs, and it has room for them. Gives them back if not.
fn absorb<K, V>(
    s: &mut Option<Box<Node<K, V>>>,
    key: K,
    value: V,
    r: Box<Node<K, V>>,
) -> Result<(), (K, V, Box<Node<K, V>>)> with {} {
    let l = match s {
        Some(l) => &mut **l,
        None => return Err((key, value, r)),
    };
    if l.pairs.len() > MIN || r.pairs.len() > MIN || l.pairs.capacity() < CAP {
        return Err((key, value, r));
    }
    let Node { first, mut pairs } = *r;
    l.pairs.push(Pair { key, value, right: first });
    while pairs.len() > 0 invariant l.pairs.len() + pairs.len() <= CAP
        && l.pairs.capacity() >= CAP
    {
        l.pairs.push(pairs.remove(0));
    }
    Ok(())
}

/// Lets `root`, if it has no pairs but a child, give way to it: what was
/// in the child is in the root's node after.
fn shrink<K, V>(root: &mut Node<K, V>) with {} {
    if root.pairs.len() > 0 {
        return;
    }
    let c = match root.first.take() {
        Some(c) => c,
        None => return,
    };
    let Node { first, pairs } = *c;
    none(replace(&mut root.first, first));
    let _empty = replace(&mut root.pairs, pairs);
}

/// Puts `sub` where there's no child, down the last children from
/// `node`. `take` calls it with what was after a leaf's pair, which there
/// never is; but T can't say so, and it keeps every pair in the map if
/// there were.
fn keep<K, V>(mut node: &mut Node<K, V>, sub: Box<Node<K, V>>) with {} {
    loop {
        let n = node.pairs.len();
        let s = slot(node, n);
        match s {
            Some(c) => node = &mut **c,
            None => {
                none(replace(s, Some(sub)));
                return;
            },
        }
    }
}

/// Gives each key and its value in the tree `node` is the root of, in the
/// keys' order, to `f`, using the tree up.
fn free<K, V, F: FnMut((K, V))>(node: Node<K, V>, f: &mut F) with F::e {
    let Node { first, pairs } = node;
    match first {
        Some(c) => free(*c, f),
        None => {},
    }
    for p in pairs {
        let Pair { key, value, right } = p;
        f((key, value));
        match right {
            Some(c) => free(*c, f),
            None => {},
        }
    }
}

/// Uses up `o`, which is known to be `None`, whatever `T` is. The checker
/// proves the `Some` arm is never taken where it's called, so `T` needn't
/// be `Discard`.
fn none<T>(o: { o: Option<T> | o.is_none() }) with {} {
    match o {
        None => {},
        Some(x) => none(Some(x)),
    }
}

/// Where `p`'s key is among `pairs`: `Ok(i)` if it's pair `i`'s key, else
/// `Err(i)`, where `i` is how many keys are less than it, so it's under
/// child `i`, if anywhere.
fn find<K, V, P: Probe<Key = K>>(
    pairs: &[Pair<K, V>],
    p: P,
) -> Result<{ i: usize | i < pairs.len() }, { i: usize | i <= pairs.len() }> with {} {
    let mut i: usize = 0;
    while i < pairs.len() invariant i <= pairs.len() {
        match p.cmp(&pairs[i].key) {
            Ordering::Less => return Err(i),
            Ordering::Equal => return Ok(i),
            Ordering::Greater => i = i + 1,
        }
    }
    Err(i)
}

/// Child `i` of `n`, if it has one.
fn child<K, V>(n: &Node<K, V>, i: usize) -> Option<&Node<K, V>> with {} {
    let s = if i == 0 {
        &n.first
    } else {
        match n.pairs.get(i - 1) {
            Some(p) => &p.right,
            None => return None,
        }
    };
    match s {
        Some(c) => Some(&**c),
        None => None,
    }
}

/// Child `i` of `n`, to change, if it has one.
fn child_mut<K, V>(n: &mut Node<K, V>, i: usize) -> Option<&mut Node<K, V>> with {} {
    let s = if i == 0 {
        &mut n.first
    } else {
        match n.pairs.get_mut(i - 1) {
            Some(p) => &mut p.right,
            None => return None,
        }
    };
    match s {
        Some(c) => Some(&mut **c),
        None => None,
    }
}

/// Where child `i` of `n` is, or its last child, if `i` is more than how
/// many pairs it has. Its callers give an `i` that isn't. `n` has as many
/// pairs after: what it gives writes only places of a child's type, and a
/// list's length isn't one (docs/109-what-a-lend-keeps.md).
fn slot<K, V>(n: &mut Node<K, V>, i: usize) -> &mut Option<Box<Node<K, V>>>
with {}
ensures
    n.pairs.len() == old(n.pairs.len()),
{
    let k = if i <= n.pairs.len() { i } else { n.pairs.len() };
    if k == 0 { &mut n.first } else { &mut n.pairs.index_mut(k - 1).right }
}

/// How many pairs `n` has, `0` if it isn't there.
fn fill<K, V>(n: Option<&Node<K, V>>) -> usize with {} {
    match n {
        Some(n) => n.pairs.len(),
        None => 0,
    }
}

/// Each key and its value in a map, by reference, in the keys' order,
/// from `Map::iter`.
#[derive(Discard)]
export struct Iter<'a, K, V> {
    /// The nodes it's in, from the root down, each with the index of the
    /// next pair of it to give, the last first.
    stack: [Option<(&'a Node<K, V>, usize)>; DEPTH],
    depth: { d: usize | d <= DEPTH },
    left: usize,
}

impl<'a, K, V> Iter<'a, K, V> {
    /// Goes down from `n` to the first leaf under it, noting each node.
    fn down(&mut self, mut n: &'a Node<K, V>) with {} ensures self.left == old(self.left) {
        loop {
            if self.depth == DEPTH {
                return;
            }
            self.stack[self.depth] = Some((n, 0));
            self.depth = self.depth + 1;
            match &n.first {
                Some(c) => n = &**c,
                None => return,
            }
        }
    }
}

impl<'a, K, V> Iterator for Iter<'a, K, V> {
    type Item = (&'a K, &'a V);
    effect e = {};

    fn next(&mut self) -> Option<(&'a K, &'a V)> {
        if self.left == 0 {
            return None;
        }
        let left = self.left;
        loop invariant self.left == left {
            if self.depth == 0 {
                return None;
            }
            match self.stack[self.depth - 1] {
                Some((n, i)) => {
                    let pairs = n.pairs.as_slice();
                    if i < pairs.len() {
                        self.stack[self.depth - 1] = Some((n, i + 1));
                        match &pairs[i].right {
                            Some(c) => self.down(&**c),
                            None => {},
                        }
                        self.left = self.left - 1;
                        return Some((&pairs[i].key, &pairs[i].value));
                    }
                    self.depth = self.depth - 1;
                },
                None => self.depth = self.depth - 1,
            }
        }
    }
}

/// It gives as many as the map has keys.
impl<'a, K, V> BoundedIterator for Iter<'a, K, V> {
    #[measure]
    fn most(&self) -> usize { self.left }
}

/// `for (k, v) in &m`: each key and its value, by reference, in the keys'
/// order, as `m.iter()` gives.
impl<'a, K, V> IntoIterator for &'a Map<K, V> {
    type IntoIter = Iter<'a, K, V>;

    fn into_iter(self) -> Iter<'a, K, V> { self.iter() }
}

/// Each key and its value in a map, the value to change, in the keys'
/// order, from `Map::iter_mut`.
#[derive(Discard)]
export struct IterMut<'a, K, V> {
    /// The pairs of each node it's in, from the root down, that it has yet
    /// to give, the last first.
    stack: [Option<core::slice::IterMut<'a, Pair<K, V>>>; DEPTH],
    depth: { d: usize | d <= DEPTH },
    left: usize,
}

impl<'a, K, V> IterMut<'a, K, V> {
    /// Goes down from `n` to the first leaf under it, noting each node's
    /// pairs.
    fn down(&mut self, mut n: &'a mut Node<K, V>) with {} ensures self.left == old(self.left) {
        loop {
            if self.depth == DEPTH {
                return;
            }
            let Node { first, pairs } = n;
            self.stack[self.depth] = Some(pairs.iter_mut());
            self.depth = self.depth + 1;
            match first {
                Some(c) => n = &mut **c,
                None => return,
            }
        }
    }
}

impl<'a, K, V> Iterator for IterMut<'a, K, V> {
    type Item = (&'a K, &'a mut V);
    effect e = {};

    fn next(&mut self) -> Option<(&'a K, &'a mut V)> {
        if self.left == 0 {
            return None;
        }
        let left = self.left;
        loop invariant self.left == left {
            if self.depth == 0 {
                return None;
            }
            let got = match &mut self.stack[self.depth - 1] {
                Some(it) => it.next(),
                None => None,
            };
            match got {
                Some(p) => {
                    let Pair { key, value, right } = p;
                    match right {
                        Some(c) => self.down(&mut **c),
                        None => {},
                    }
                    self.left = self.left - 1;
                    return Some((&*key, value));
                },
                None => self.depth = self.depth - 1,
            }
        }
    }
}

/// It gives as many as the map has keys.
impl<'a, K, V> BoundedIterator for IterMut<'a, K, V> {
    #[measure]
    fn most(&self) -> usize { self.left }
}

/// `for (k, v) in &mut m`: each key and its value, the value to change, in
/// the keys' order, as `m.iter_mut()` gives. How many keys it has stays the
/// same.
impl<'a, K, V> IntoIterator for &'a mut Map<K, V> {
    type IntoIter = IterMut<'a, K, V>;

    fn into_iter(self) -> { it: IterMut<'a, K, V> | it.most() == old(self.len()) }
    ensures
        self.len() == old(self.len()),
    { self.iter_mut() }
}

/// Each key in a map, in order, from `Map::keys`.
#[derive(Discard)]
export struct Keys<'a, K, V> { iter: Iter<'a, K, V> }

impl<'a, K, V> Iterator for Keys<'a, K, V> {
    type Item = &'a K;
    effect e = {};

    fn next(&mut self) -> Option<&'a K> {
        match self.iter.next() {
            Some((k, _)) => Some(k),
            None => None,
        }
    }
}

impl<'a, K, V> BoundedIterator for Keys<'a, K, V> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// Each value in a map, in its key's order, from `Map::values`.
#[derive(Discard)]
export struct Values<'a, K, V> { iter: Iter<'a, K, V> }

impl<'a, K, V> Iterator for Values<'a, K, V> {
    type Item = &'a V;
    effect e = {};

    fn next(&mut self) -> Option<&'a V> {
        match self.iter.next() {
            Some((_, v)) => Some(v),
            None => None,
        }
    }
}

impl<'a, K, V> BoundedIterator for Values<'a, K, V> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// Each value in a map, to change, in its key's order, from
/// `Map::values_mut`.
#[derive(Discard)]
export struct ValuesMut<'a, K, V> { iter: IterMut<'a, K, V> }

impl<'a, K, V> Iterator for ValuesMut<'a, K, V> {
    type Item = &'a mut V;
    effect e = {};

    fn next(&mut self) -> Option<&'a mut V> {
        match self.iter.next() {
            Some((_, v)) => Some(v),
            None => None,
        }
    }
}

impl<'a, K, V> BoundedIterator for ValuesMut<'a, K, V> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// Two maps are equal if they have the same keys, with equal values.
impl<K: Eq, V: Eq> Eq for Map<K, V> {
    fn eq(&self, other: &Map<K, V>) -> bool {
        if self.len() != other.len() {
            return false;
        }
        let mut theirs = other.iter();
        for (k, v) in self.iter() {
            match theirs.next() {
                Some((j, w)) => {
                    if !k.eq(j) || !v.eq(w) {
                        return false;
                    }
                },
                None => return false,
            }
        }
        true
    }
}

/// Its keys and values, in braces, in the keys' order: `{1: "a", 2: "b"}`.
impl<K: Debug, V: Debug> Debug for Map<K, V> {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        w.write_char('{')?;
        let mut first = true;
        for (k, v) in self.iter() {
            if !first {
                w.write_str(", ")?;
            }
            first = false;
            Debug::fmt(k, w)?;
            w.write_str(": ")?;
            Debug::fmt(v, w)?;
        }
        w.write_char('}')
    }
}
