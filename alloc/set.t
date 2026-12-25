//! Ordered sets: values, each once, kept in order.
//!
//! A set is a map whose values are `()`: a B-tree of its keys (see
//! `crate::map`).

use core::fmt::{Debug, Write};
use core::iter::FromIterator;

use crate::map::{Keys, Map, Probe};

/// Values of type `K`, each once, in order.
///
/// It's `Discard` if its values are: dropping it drops each. One whose
/// values aren't is used up by `free_with`.
///
/// ```
/// use alloc::list::List;
/// use alloc::set::Set;
///
/// let mut seen = Set::new();
/// assert(seen.insert(3u32));
/// assert(seen.insert(1));
/// assert(!seen.insert(3)); // It's there.
/// assert(seen.contains(&1));
/// let l: List<u32> = seen.iter().map(|k| *k).collect();
/// assert_eq(l.as_slice(), [1, 3].as_slice());
/// ```
#[derive(Discard where K: Discard, Send where K: Send, Sync where K: Sync)]
export struct Set<K> { map: Map<K, ()> }

impl<K> Set<K> {
    /// An empty set. It allocates nothing until a value's put in.
    export fn new() -> { s: Set<K> | s.len() == 0 } ends { Set { map: Map::new() } }

    /// How many values it has.
    #[measure]
    export fn len(&self) -> usize { self.map.len() }

    /// Has it none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// Is the value `p` stands for in it?
    export fn contains<P: Probe<Key = K>>(&self, p: P) -> bool { self.map.contains_key(p) }

    /// The value `p` stands for, as the set has it, if it's there.
    export fn get<P: Probe<Key = K>>(&self, p: P) -> Option<&K> {
        match self.map.get_key_value(p) {
            Some((k, _)) => Some(k),
            None => None,
        }
    }

    /// Takes the value `p` stands for out, if it's there.
    export fn take<P: Probe<Key = K>>(&mut self, p: P) -> Option<K> {
        match self.map.remove_entry(p) {
            Some((k, _)) => Some(k),
            None => None,
        }
    }

    /// The least value, if it has any.
    export fn first(&self) -> Option<&K> {
        match self.map.first_key_value() {
            Some((k, _)) => Some(k),
            None => None,
        }
    }

    /// The greatest value, if it has any.
    export fn last(&self) -> Option<&K> {
        match self.map.last_key_value() {
            Some((k, _)) => Some(k),
            None => None,
        }
    }

    /// Each value, in order.
    export fn iter(&self) -> { it: Keys<K, ()> | it.most() == self.len() } { self.map.keys() }

    /// Gives each value, in order, to `f`, using the set up: for one whose
    /// values aren't `Discard`.
    export fn free_with<F: FnMut(K) + Discard>(self, mut f: F) with F::e {
        let Set { map } = self;
        map.free_with(|(k, _)| f(k))
    }
}

impl<K: Ord> Set<K> {
    /// Takes the least value out, if it has any.
    export fn pop_first(&mut self) -> Option<K> {
        match self.map.pop_first() {
            Some((k, _)) => Some(k),
            None => None,
        }
    }

    /// Takes the greatest value out, if it has any.
    export fn pop_last(&mut self) -> Option<K> {
        match self.map.pop_last() {
            Some((k, _)) => Some(k),
            None => None,
        }
    }
}

impl<K: Ord + Discard> Set<K> {
    /// Puts `k` in, and says if it wasn't there. If it was, the one that
    /// was there stays, and `k` is thrown away.
    export fn insert(&mut self, k: K) -> bool with alloc { self.map.insert(k, ()).is_none() }

    /// Takes the value `p` stands for out, and says if it was there.
    export fn remove<P: Probe<Key = K>>(&mut self, p: P) -> bool { self.take(p).is_some() }
}

/// A set of an iterator's values: what `it.collect()` makes, where it's a
/// set. A value given again is thrown away, as `insert` throws it away.
impl<K: Ord + Discard> FromIterator for Set<K> {
    type Item = K;
    effect e = alloc;

    fn empty() -> Set<K> ends { Set::new() }

    fn push(&mut self, k: K) with alloc {
        let _ = self.insert(k);
    }
}

/// `for k in &s`: each value, by reference, in order, as `s.iter()`
/// gives.
impl<'a, K> IntoIterator for &'a Set<K> {
    type IntoIter = Keys<'a, K, ()>;

    fn into_iter(self) -> Keys<'a, K, ()> { self.iter() }
}

/// Two sets are equal if they have the same values.
impl<K: Eq> Eq for Set<K> {
    fn eq(&self, other: &Set<K>) -> bool { self.map.eq(&other.map) }
}

/// Its values, in braces, in order: `{1, 2, 3}`.
impl<K: Debug> Debug for Set<K> {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        w.write_char('{')?;
        let mut first = true;
        for k in self.iter() {
            if !first {
                w.write_str(", ")?;
            }
            first = false;
            Debug::fmt(k, w)?;
        }
        w.write_char('}')
    }
}
