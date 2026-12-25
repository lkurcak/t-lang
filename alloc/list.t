//! Lists: dense, resizable arrays.

use core::cmp::Ordering;
use core::fmt::{Debug, Display, Write};
use core::io;
use core::iter::FromIterator;
use core::num::greatest;
use core::ops::Range;
use core::slice::{Iter, IterMut};

use crate::raw::RawBuf;
use crate::string::String;

/// A list of `T`s, one after another in a buffer on the heap, which grows
/// as values are pushed. `get` sees a value by its index, from `0` up to,
/// not including, `len()`, and `as_slice` sees them all, as a slice.
///
/// It's `Discard` if its values are: dropping it drops each of them, front
/// to back, and frees its buffer. One of values that aren't is used up by
/// `free_with`.
///
/// # Invariant
///
/// Slots `0..len` of `buf` hold values, and the rest don't. Every `unsafe`
/// block here counts on it, and every method keeps it. Its fields are
/// private, so nothing else can break it. That `len <= buf.cap()` is a
/// refinement, which the checker proves each method keeps.
///
/// ```
/// use alloc::list::List;
///
/// let mut l = List::new();
/// l.push(3u8);
/// l.push(5);
/// assert_eq(&l[1], &5);
/// assert_eq(&l.get(2), &None);
/// for x in &l {
///     assert(*x >= 3);
/// }
/// ```
#[derive(Send where T: Send, Sync where T: Sync)]
export struct List<T> { buf: RawBuf<T>, len: { n: usize | n <= buf.cap() } }

impl<T> List<T> {
    /// An empty list. It allocates nothing until something's pushed.
    export fn new() -> { l: List<T> | l.len() == 0 } ends { List { buf: RawBuf::empty(), len: 0 } }

    /// An empty list with room for `cap` values before it grows.
    #[blame_caller]
    export fn with_capacity(cap: usize) -> { l: List<T> | l.len() == 0 && l.capacity() == cap }
    with alloc ends
    { List { buf: RawBuf::new(cap), len: 0 } }

    /// How many values it holds. It's a measure, so refinements can say
    /// it: `l[i]` needs `i < l.len()`. It's at most the greatest `isize`,
    /// as its buffer's room is.
    #[measure]
    export fn len(&self) -> { n: usize | n <= greatest::<isize>() } { self.len }

    /// Does it hold none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// How many values it has room for before it grows: at most the
    /// greatest `isize`.
    #[measure]
    export fn capacity(&self) -> { n: usize | n <= greatest::<isize>() } { self.buf.cap() }

    /// Puts `v` at the end. When there's no room, it doubles the buffer
    /// first, which moves its values somewhere new: so it allocates only
    /// then. A list as long as a `usize` can count has no room, and its
    /// buffer can't double, which aborts, as running out of memory does.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let mut l = List::new();
    /// l.push('a');
    /// l.push('b');
    /// assert_eq(&l.len(), &2);
    /// assert_eq(&l[1], &'b');
    /// ```
    #[blame_caller]
    export fn push(&mut self, v: T)
    with alloc if self.len() == self.capacity() ends
    ensures
        self.len() == old(self.len()) + 1,
        self.capacity() >= old(self.capacity()),
    {
        let cap = self.buf.cap();
        if self.len == cap {
            self.buf.grow(if cap == 0 { 4 } else { cap });
        }
        // SAFETY: slot `len` is past those that hold values, so it holds
        // none.
        unsafe { self.buf.write(self.len, v) };
        self.len = self.len + 1;
    }

    /// Takes the last value out, or `None` if it's empty.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let mut l = List::from_slice([1u8, 2].as_slice());
    /// assert_eq(&l.pop(), &Some(2));
    /// assert_eq(&l.pop(), &Some(1));
    /// assert_eq(&l.pop(), &None);
    /// ```
    export fn pop(&mut self) -> { r: Option<T> | r.is_some() == (old(self.len()) > 0) }
    ends
    ensures
        self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0),
        self.capacity() == old(self.capacity()),
    {
        if self.len == 0 {
            return None;
        }
        self.len = self.len - 1;
        // SAFETY: slot `len` held the last value, and is past those that
        // hold values now.
        Some(unsafe { self.buf.read(self.len) })
    }

    /// Puts `v` at `i`, which is at most `len()`, and the values from `i`
    /// on one place further back: `insert(len(), v)` is `push(v)`. It's
    /// `push`, and then swaps, so it takes time in how many values it
    /// moves, and allocates only when `push` does.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let mut l = List::from_slice(["a", "c"].as_slice());
    /// l.insert(1, "b");
    /// assert_eq(l.as_slice(), ["a", "b", "c"].as_slice());
    /// ```
    #[blame_caller]
    export fn insert(&mut self, i: { i: usize | i <= self.len() }, v: T)
    with alloc if self.len() == self.capacity() ends
    ensures
        self.len() == old(self.len()) + 1,
        self.capacity() >= old(self.capacity()),
    {
        self.push(v);
        let s = self.as_mut_slice();
        let mut j = s.len() - 1;
        while j > i invariant j < s.len() ends by j {
            s.swap(j - 1, j);
            j = j - 1;
        }
    }

    /// Takes out the value at `i`, which is less than `len()`, moving the
    /// values after it one place forward. It's swaps, and then `pop`, so it
    /// takes time in how many values it moves.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let mut l = List::from_slice(["a", "b", "c"].as_slice());
    /// assert_eq(l.remove(0), "a");
    /// assert_eq(l.as_slice(), ["b", "c"].as_slice());
    /// ```
    export fn remove(&mut self, i: { i: usize | i < self.len() }) -> T
    ends
    ensures
        self.len() + 1 == old(self.len()),
        self.len() < self.capacity(),
        self.capacity() == old(self.capacity()),
    {
        let s = self.as_mut_slice();
        let mut j = i;
        while j + 1 < s.len() invariant j < s.len() ends by s.len() - j {
            s.swap(j, j + 1);
            j = j + 1;
        }
        self.pop().unwrap()
    }

    /// Its values, as a slice, as many as it holds.
    export fn as_slice(&self) -> { s: &[T] | s.len() == self.len() } ends {
        // SAFETY: slots `0..len` hold values.
        unsafe { self.buf.slice(0, self.len) }
    }

    /// Its values, as a slice to change, as many as it holds. What's
    /// written through it is `T`s, so the list is as long after (docs/59).
    export fn as_mut_slice(&mut self) -> { s: &mut [T] | s.len() == old(self.len()) }
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        // SAFETY: slots `0..len` hold values.
        unsafe { self.buf.slice_mut(0, self.len) }
    }

    /// The value at `i`, which is less than `len()`, so there's one: `l[i]`
    /// is `*l.index(i)`.
    export fn index(&self, i: { i: usize | i < self.len() }) -> &T ends { &self.as_slice()[i] }

    /// The value at `i`, which is less than `len()`, to change: `l[i] = v`
    /// is `*l.index_mut(i) = v`. The list is as long after, whatever's
    /// written there.
    export fn index_mut(&mut self, i: { i: usize | i < self.len() }) -> &mut T
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { &mut self.as_mut_slice()[i] }

    /// Puts `v` at `i`, which is less than `len()`, and gives back what was
    /// there. Unlike `l[i] = v`, it lends the list only for the call, so it
    /// works on a list that's a refined field, whose refinements the
    /// checker then knows still hold: the length is the same.
    export fn replace(&mut self, i: { i: usize | i < self.len() }, v: T) -> T
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        // SAFETY: slots `0..len` hold values. The slice borrows `buf`, not
        // the list, so the checker sees `len` stay as it was.
        let s = unsafe { self.buf.slice_mut(0, self.len) };
        core::mem::replace(&mut s[i], v)
    }

    /// Its values from index `r.start()` up to, not including, `r.end()`,
    /// as a slice: `l.slice(1..3)`. The range is in it, so they're there.
    export fn slice<'a>(
        &'a self,
        r: { r: Range<usize> | r.start() <= r.end() && r.end() <= self.len() },
    ) -> { t: &'a [T] | t.len() + r.start() == r.end() } ends { self.as_slice().slice(r) }

    /// Its values from index `r.start()` up to, not including, `r.end()`,
    /// as a slice to change them through.
    export fn slice_mut<'a>(
        &'a mut self,
        r: { r: Range<usize> | r.start() <= r.end() && r.end() <= self.len() },
    ) -> { t: &'a mut [T] | t.len() + r.start() == r.end() }
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().slice_mut(r) }

    /// The value at `i`, or `None` if there's none: if `i` isn't less than
    /// `len()`, as its result says.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let l = List::from_slice([5u8, 7].as_slice());
    /// assert_eq(&l.get(1), &Some(&7));
    /// assert_eq(&l.get(2), &None);
    /// ```
    export fn get(&self, i: usize) -> { r: Option<&T> | r.is_some() == (i < self.len()) } ends {
        self.as_slice().get(i)
    }

    /// The value at `i`, to change, or `None` if there's none.
    export fn get_mut(&mut self, i: usize) -> Option<&mut T>
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().get_mut(i) }

    /// The first value, or `None` if it's empty: so a `Some` says it isn't.
    export fn first(&self) -> { r: Option<&T> | r.is_some() == (self.len() > 0) } ends {
        self.as_slice().first()
    }

    /// The last value, or `None` if it's empty: so a `Some` says it isn't.
    export fn last(&self) -> { r: Option<&T> | r.is_some() == (self.len() > 0) } ends {
        self.as_slice().last()
    }

    /// Its values, by reference, front to back.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let l = List::from_slice([5u8, 7].as_slice());
    /// let mut sum = 0u64;
    /// for n in l.iter() {
    ///     // Each is a `&u8`.
    ///     sum = checked_add(sum, *n as u64).unwrap();
    /// }
    /// assert_eq(&sum, &12);
    /// ```
    export fn iter(&self) -> { it: Iter<T> | it.len() == self.len() } ends {
        self.as_slice().iter()
    }

    /// Its values, to change, front to back.
    export fn iter_mut(&mut self) -> { it: IterMut<T> | it.len() == old(self.len()) }
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().iter_mut() }

    /// Swaps the values at `i` and `j`, which are less than `len()`, as
    /// `l[i]` is.
    export fn swap(&mut self, i: { i: usize | i < self.len() }, j: { j: usize | j < self.len() })
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().swap(i, j) }

    /// Puts its values in the order `f` says, those it says are `Equal` in
    /// the order they were in, as its slice's `sort_by`:
    /// `l.sort_by(|a, b| b.cmp(a))` is greatest first.
    #[blame_caller]
    export fn sort_by<F: FnMut(&T, &T) -> Ordering + Discard>(&mut self, f: F)
    with F::e
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().sort_by(f) }

    /// Puts its values in the order of what `f` gives of each, least first,
    /// those of equal keys in the order they were in, as its slice's
    /// `sort_by_key`: `l.sort_by_key(|w| w.len())`.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let mut words = List::from_slice(["pear", "fig", "apple"].as_slice());
    /// words.sort_by_key(|w| w.len());
    /// assert_eq(words.as_slice(), ["fig", "pear", "apple"].as_slice());
    /// ```
    #[blame_caller]
    export fn sort_by_key<K: Ord + Discard, F: FnMut(&T) -> K + Discard>(&mut self, f: F)
    with F::e
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().sort_by_key(f) }

    /// Gives each value, front to back, to `f`, and then the buffer back.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// // It can't be dropped, so a list of them can't be either.
    /// struct Ticket { price: u32 }
    ///
    /// impl Ticket {
    ///     fn tear(self) -> u32 {
    ///         let Ticket { price } = self;
    ///         price
    ///     }
    /// }
    ///
    /// fn main() {
    ///     let mut l = List::new();
    ///     l.push(Ticket { price: 5 });
    ///     l.push(Ticket { price: 7 });
    ///     let mut paid = 0;
    ///     l.free_with(|t| paid = checked_add(paid, t.tear()).unwrap());
    ///     assert_eq(&paid, &12);
    /// }
    /// ```
    export fn free_with<F: FnMut(T) + Discard>(mut self, mut f: F) with F::e {
        let mut i: usize = 0;
        while i < self.len {
            // SAFETY: slots `i..len` still hold values, and slot `i` is
            // read only this once.
            f(unsafe { self.buf.read(i) });
            i = i + 1;
        }
        // SAFETY: the values in slots `0..len` have been read out, and the
        // slots after them never held any, so every slot is empty.
        unsafe { self.buf.free() };
    }
}

/// `for x in &l`: a reference to each of its values, front to back, as
/// `l.iter()` gives.
impl<'a, T> IntoIterator for &'a List<T> {
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> { it: Iter<'a, T> | it.len() == self.len() } ends { self.iter() }
}

/// `for x in &mut l`: a reference to change each of its values through,
/// front to back, as `l.iter_mut()` gives. How many there are stays the
/// same.
impl<'a, T> IntoIterator for &'a mut List<T> {
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> { it: IterMut<'a, T> | it.len() == old(self.len()) }
    ends
    ensures
        self.len() == old(self.len()),
    { self.iter_mut() }
}

/// `for x in l`: its values, front to back, taken out of it. What the
/// loop leaves, by `break`, is dropped with the iterator.
impl<T> IntoIterator for List<T> {
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> { it: IntoIter<T> | it.len() == self.len() } ends {
        let List { buf, len } = self;
        IntoIter { buf, len, next: 0 }
    }
}

/// A list of an iterator's values, in order: what `it.collect()` makes,
/// where it's a list.
impl<T> FromIterator for List<T> {
    type Item = T;
    effect e = alloc;

    fn empty() -> List<T> ends { List::new() }

    #[blame_caller]
    fn push(&mut self, x: T) with alloc ends { self.push(x) }
}

/// What `for x in l` goes through: the values of a list it took, front to
/// back, each taken out of its buffer in turn.
///
/// # Invariant
///
/// Slots `next..len` of `buf` hold values, and the rest don't: those
/// before `next` were read out, and those from `len` on never held any.
#[derive(Send where T: Send, Sync where T: Sync)]
export struct IntoIter<T> {
    buf: RawBuf<T>,
    len: { n: usize | n <= buf.cap() },
    next: { i: usize | i <= len },
}

/// How many values it has yet to give: those in slots `next..len`.
impl<T> BoundedIterator for IntoIter<T> {
    #[measure]
    fn most(&self) -> usize { self.len - self.next }
}

/// And no fewer.
impl<T> ExactSizeIterator for IntoIter<T> {}

/// Gives the next value, until there are none: then `None`, and from then
/// on, as `ExactSizeIterator`'s law says.
impl<T> Iterator for IntoIter<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> ends {
        let i = self.next;
        if i < self.len {
            self.next = i + 1;
            // SAFETY: slot `i` is in `next..len`, so holds a value, and
            // `next` is past it now, so it's read only this once.
            Some(unsafe { self.buf.read(i) })
        } else {
            None
        }
    }
}

/// Drops the values it hasn't given, front to back, and gives the buffer
/// back.
impl<T: Discard> Discard for IntoIter<T> {
    fn discard(mut self) ends {
        while let Some(_x) = self.next() ends by self.len() {}
        let IntoIter { buf, len: _, next: _ } = self;
        // SAFETY: every value in slots `0..len` has been read out, and the
        // slots after them never held any, so every slot is empty.
        unsafe { buf.free() };
    }
}

/// One that's given all its values holds none, whatever they are: it
/// only gives the buffer back. So a `for` over a list of values that
/// aren't `Discard` uses its iterator up when it runs to its end
/// (docs/80-discard-when.md).
impl<T> Discard for { it: IntoIter<T> | it.len() == 0 } {
    fn discard(self) ends {
        let IntoIter { buf, len: _, next: _ } = self;
        // SAFETY: `next == len`, so every value in slots `0..len` has been
        // read out, and the slots after them never held any.
        unsafe { buf.free() };
    }
}

/// Drops its values, front to back, and gives the buffer back.
impl<T: Discard> Discard for List<T> {
    fn discard(mut self) ends {
        let mut i: usize = 0;
        while i < self.len ends by self.len - i {
            // SAFETY: slots `i..len` still hold values, and slot `i` is
            // read only this once.
            let _x = unsafe { self.buf.read(i) };
            i = i + 1;
        }
        // SAFETY: the values in slots `0..len` have been read out, and the
        // slots after them never held any, so every slot is empty.
        unsafe { self.buf.free() };
    }
}

/// An empty one holds no values, whatever they'd be: it only gives the
/// buffer back. So a list of values that aren't `Discard` may be dropped
/// where it's known to be empty (docs/80-discard-when.md).
impl<T> Discard for { l: List<T> | l.len() == 0 } {
    fn discard(self) ends {
        let List { buf, len: _ } = self;
        // SAFETY: `len == 0`, so no slot holds a value.
        unsafe { buf.free() };
    }
}

impl<T: Copy> List<T> {
    /// A list of `n` copies of `v`.
    ///
    /// ```
    /// use alloc::list::List;
    ///
    /// let l = List::filled(3, '-');
    /// assert_eq(l.as_slice(), ['-', '-', '-'].as_slice());
    /// ```
    #[blame_caller]
    export fn filled(n: usize, v: T) -> { l: List<T> | l.len() == n } with alloc ends {
        // Written straight into the buffer, not pushed: a loop of stores,
        // which a C compiler makes a fill, where a push each checks the
        // capacity and keeps the length in memory.
        let mut buf = RawBuf::new(n);
        let mut i: usize = 0;
        while i < n invariant buf.cap() == n ends by n - i {
            // SAFETY: slots below `i` hold values and the rest don't, so
            // slot `i` is uninitialised.
            unsafe { buf.write(i, v) };
            i = i + 1;
        }
        List { buf, len: n }
    }

    /// A list of copies of the values of `s`.
    #[blame_caller]
    export fn from_slice(s: &[T]) -> { l: List<T> | l.len() == s.len() } with alloc ends {
        let mut list = List::with_capacity(s.len());
        list.extend_from_slice(s);
        list
    }

    /// Puts copies of the values of `s` at the end, all at once. When
    /// there isn't room for them, it grows the buffer first, to twice what
    /// it was or to fit them, whichever is more, which moves its values
    /// somewhere new. `s` can't be any of the list's values, as the list is
    /// lent `&mut` while it's read.
    #[blame_caller]
    export fn extend_from_slice(&mut self, s: &[T])
    with alloc ends
    ensures
        self.len() == old(self.len()) + s.len(),
    {
        let n = s.len();
        let cap = self.buf.cap();
        let room = cap - self.len;
        if room < n {
            let need = n - room;
            self.buf.grow(if need > cap { need } else { cap });
        }
        // SAFETY: slots `len..len + n` are past those that hold values, so
        // they hold none.
        unsafe { self.buf.copy_in(self.len, s) };
        self.len = self.len + n;
    }
}

impl<T: Discard> List<T> {
    /// Puts `v` at `i`, which is less than `len()`, dropping what was there:
    /// `replace`, for values that can be dropped.
    export fn set(&mut self, i: { i: usize | i < self.len() }, v: T)
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        let _ = self.replace(i, v);
    }

    /// Throws away the values from index `n` on, if there are any, so it
    /// holds at most `n`. It's `pop` until then, so safe code.
    export fn truncate(&mut self, n: usize)
    ends
    ensures
        self.len() <= n,
        self.capacity() == old(self.capacity()),
    {
        while self.len > n invariant self.capacity() == old(self.capacity()) ends by self.len {
            self.pop();
        }
    }

    /// Throws all its values away, keeping the buffer for more.
    export fn clear(&mut self)
    ends
    ensures
        self.len() == 0,
        self.capacity() == old(self.capacity()),
    { self.truncate(0) }
}

impl<D: Display> List<D> {
    /// Its values written as text, as `f"{x}"` writes each, with `sep`
    /// between each two, as its slice's `join`.
    #[blame_caller]
    export fn join(&self, sep: &str) -> String with alloc { self.as_slice().join(sep) }
}

impl<T: Eq> List<T> {
    /// Is one of its values equal to `x`?
    export fn contains(&self, x: &T) -> bool ends { self.as_slice().contains(x) }
}

impl<T: Ord> List<T> {
    /// Puts its values in order, least first, those that are equal in the
    /// order they were in, as its slice's `sort`: it allocates nothing.
    export fn sort(&mut self)
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    { self.as_mut_slice().sort() }
}

/// Lists are equal when their values are, one by one, as their slices.
impl<T: Eq> Eq for List<T> {
    fn eq(&self, other: &List<T>) -> bool ends { self.as_slice() == other.as_slice() }
}

/// Lists in the order of their slices: value by value, the first that
/// differ deciding.
impl<T: Ord> Ord for List<T> {
    fn cmp(&self, other: &List<T>) -> Ordering ends { self.as_slice().cmp(other.as_slice()) }
}

/// Its values, in brackets, as its slice's: `[1, 2, 3]`.
impl<T: Debug> Debug for List<T> {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        Debug::fmt(self.as_slice(), w)
    }
}

/// Writing bytes to a list puts them at its end. It never fails, but it
/// can run out of memory, as `push` can.
impl io::Write for List<u8> {
    effect e = alloc;

    fn write_all(&mut self, buf: &[u8]) -> Result<(), io::Error> with alloc ends {
        for b in buf.iter() {
            self.push(*b);
        }
        Ok(())
    }

    /// Nothing waits: it's all in the list already.
    fn flush(&mut self) -> Result<(), io::Error> ends { Ok(()) }
}
