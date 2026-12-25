//! Deques: queues with two ends, in a buffer used as a ring.

use core::fmt::{Debug, Write};
use core::iter::FromIterator;
use core::num::greatest;

use crate::raw::RawBuf;

/// A double-ended queue of `T`s: values go in and come out at either end,
/// in constant time. `push_back` and `pop_front` make it a queue, first in
/// first out, as a breadth-first search wants; `push_front` and `pop_back`
/// are the other ends. `d[i]` is the value `i` places from the front.
///
/// Its values are in a buffer on the heap, used as a ring: from slot `head`
/// to the buffer's end, and then on from slot 0, `len` of them in all. When
/// there's no room it doubles the buffer, as a `List` does, so a push takes
/// constant time on average and moves no value but when it grows.
///
/// It's `Discard` if its values are: dropping it drops each of them, front
/// to back, and frees its buffer. One of values that aren't is used up by
/// `free_with`.
///
/// # Invariant
///
/// The `len` slots from `head` on, going round from the buffer's last slot
/// to slot 0, hold values, and the rest don't: slot `at(i)` holds the value
/// `i` places from the front. Every `unsafe` block here counts on it, and
/// every method keeps it. That `head` and `len` are at most `buf.cap()` are
/// refinements, which the checker proves each method keeps.
///
/// ```
/// use alloc::deque::Deque;
///
/// let mut queue = Deque::new();
/// queue.push_back('b');
/// queue.push_back('c');
/// queue.push_front('a');
/// assert_eq(&queue.pop_front(), &Some('a'));
/// assert_eq(&queue.pop_back(), &Some('c'));
/// assert_eq(&queue.len(), &1);
/// ```
#[derive(Send where T: Send, Sync where T: Sync)]
export struct Deque<T> {
    buf: RawBuf<T>,
    head: { h: usize | h <= buf.cap() },
    len: { n: usize | n <= buf.cap() },
}

impl<T> Deque<T> {
    /// An empty deque. It allocates nothing until something's pushed.
    export fn new() -> { d: Deque<T> | d.len() == 0 } ends {
        Deque { buf: RawBuf::empty(), head: 0, len: 0 }
    }

    /// An empty deque with room for `cap` values before it grows.
    #[blame_caller]
    export fn with_capacity(cap: usize) -> { d: Deque<T> | d.len() == 0 && d.capacity() == cap }
    with alloc ends
    { Deque { buf: RawBuf::new(cap), head: 0, len: 0 } }

    /// How many values it holds. It's a measure, so refinements can say
    /// it: `d[i]` needs `i < d.len()`.
    #[measure]
    export fn len(&self) -> usize { self.len }

    /// Does it hold none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// How many values it has room for before it grows.
    #[measure]
    export fn capacity(&self) -> usize { self.buf.cap() }

    /// The slot of the value `i` places from the front: `head + i`, or, past
    /// the buffer's end, as far on from slot 0.
    fn at(&self, i: { i: usize | i < self.buf.cap() }) -> { p: usize | p < self.buf.cap() }
    with {} ends
    {
        let room = self.buf.cap() - self.head;
        if i < room { self.head + i } else { i - room }
    }

    /// Doubles the buffer, which is full, keeping each value where `at`
    /// finds it: those that went round to slot 0 move to after the old
    /// end, which they follow.
    #[blame_caller]
    fn grow(&mut self)
    with alloc
    ensures
        self.len() == old(self.len()),
        self.capacity() > old(self.capacity()),
    {
        let cap = self.buf.cap();
        self.buf.grow(if cap == 0 { 4 } else { cap });
        let room = cap - self.head;
        if self.len > room {
            let wrapped = self.len - room;
            let mut i: usize = 0;
            while i < wrapped invariant self.buf.cap() == cap + cap {
                // SAFETY: slots `0..wrapped` held the values past the old
                // end, and those below `i` have moved; slots from `cap` on
                // are new, and those below `cap + i` filled.
                unsafe {
                    let v = self.buf.read(i);
                    self.buf.write(cap + i, v);
                }
                i = i + 1;
            }
        }
    }

    /// Puts `v` at the back. When there's no room, it doubles the buffer
    /// first, which moves its values somewhere new: so it allocates only
    /// then.
    #[blame_caller]
    export fn push_back(&mut self, v: T)
    with alloc if self.len() == self.capacity()
    ensures
        self.len() == old(self.len()) + 1,
        self.capacity() >= old(self.capacity()),
    {
        if self.len == self.buf.cap() {
            self.grow();
        }
        let p = self.at(self.len);
        // SAFETY: slot `at(len)` is past those that hold values, so it holds
        // none.
        unsafe { self.buf.write(p, v) };
        self.len = self.len + 1;
    }

    /// Puts `v` at the front, as `push_back` puts it at the back.
    #[blame_caller]
    export fn push_front(&mut self, v: T)
    with alloc if self.len() == self.capacity()
    ensures
        self.len() == old(self.len()) + 1,
        self.capacity() >= old(self.capacity()),
    {
        if self.len == self.buf.cap() {
            self.grow();
        }
        let h = if self.head == 0 { self.buf.cap() - 1 } else { self.head - 1 };
        // SAFETY: slot `h` is the one before the front, round the ring,
        // which holds no value, as there's room for one more.
        unsafe { self.buf.write(h, v) };
        self.head = h;
        self.len = self.len + 1;
    }

    /// Takes the front value out, or `None` if it's empty.
    export fn pop_front(&mut self) -> { r: Option<T> | r.is_some() == (old(self.len()) > 0) }
    ends
    ensures
        self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0),
        self.capacity() == old(self.capacity()),
    {
        if self.len == 0 {
            return None;
        }
        let p = self.at(0);
        // SAFETY: slot `at(0)` holds the front value, and the front is the
        // slot after it from now on, so it's read only this once.
        let v = unsafe { self.buf.read(p) };
        self.head = p + 1;
        self.len = self.len - 1;
        Some(v)
    }

    /// Takes the back value out, or `None` if it's empty.
    export fn pop_back(&mut self) -> { r: Option<T> | r.is_some() == (old(self.len()) > 0) }
    ends
    ensures
        self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0),
        self.capacity() == old(self.capacity()),
    {
        if self.len == 0 {
            return None;
        }
        let p = self.at(self.len - 1);
        self.len = self.len - 1;
        // SAFETY: slot `at(len - 1)` held the back value, and is past those
        // that hold values now.
        Some(unsafe { self.buf.read(p) })
    }

    /// The value `i` places from the front, which is less than `len()`, so
    /// there's one: `d[i]` is `*d.index(i)`.
    export fn index(&self, i: { i: usize | i < self.len() }) -> &T ends {
        let p = self.at(i);
        // SAFETY: slot `at(i)` holds a value, as `i < len`.
        let s = unsafe { self.buf.slice(p, p + 1) };
        &s[0]
    }

    /// The value `i` places from the front, to change: `d[i] = v` is
    /// `*d.index_mut(i) = v`.
    export fn index_mut(&mut self, i: { i: usize | i < self.len() }) -> &mut T
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        let p = self.at(i);
        // SAFETY: slot `at(i)` holds a value, as `i < len`. The slice
        // borrows `buf`, not the deque, so `len` stays as it was.
        let s = unsafe { self.buf.slice_mut(p, p + 1) };
        &mut s[0]
    }

    /// The value `i` places from the front, or `None` if there's none: if
    /// `i` isn't less than `len()`.
    export fn get(&self, i: usize) -> Option<&T> ends {
        if i < self.len { Some(self.index(i)) } else { None }
    }

    /// The value `i` places from the front, to change, or `None` if there's
    /// none.
    export fn get_mut(&mut self, i: usize) -> Option<&mut T>
    ends
    ensures
        self.len() == old(self.len()),
        self.capacity() == old(self.capacity()),
    {
        if i < self.len { Some(self.index_mut(i)) } else { None }
    }

    /// The front value, or `None` if it's empty.
    export fn front(&self) -> Option<&T> ends { self.get(0) }

    /// The back value, or `None` if it's empty.
    export fn back(&self) -> Option<&T> ends {
        if self.len == 0 { None } else { self.get(self.len - 1) }
    }

    /// Its values, front to back, as two slices, one after the other: those
    /// from the front up to the buffer's end, and those that went round to
    /// its start, which is empty if none did.
    export fn as_slices(&self) -> { s: (&[T], &[T]) | s.0.len() + s.1.len() == self.len() } ends {
        let room = self.buf.cap() - self.head;
        if self.len <= room {
            // SAFETY: the `len` slots from `head` hold values, and none went
            // round; slots `0..0` are none.
            unsafe { (self.buf.slice(self.head, self.head + self.len), self.buf.slice(0, 0)) }
        } else {
            // SAFETY: slots `head..cap` hold values, and the rest of them,
            // `len - room`, are from slot 0 on.
            unsafe {
                (self.buf.slice(self.head, self.buf.cap()), self.buf.slice(0, self.len - room))
            }
        }
    }

    /// Its values, by reference, front to back.
    export fn iter(&self) -> { it: Iter<T> | it.len() == self.len() } ends {
        let (a, b) = self.as_slices();
        Iter { a, b }
    }

    /// Gives each value, front to back, to `f`, and then the buffer back.
    export fn free_with<F: FnMut(T) + Discard>(mut self, mut f: F) with F::e {
        while let Some(v) = self.pop_front() {
            f(v);
        }
        let Deque { buf, head: _, len: _ } = self;
        // SAFETY: `pop_front` gave `None`, so `len` is 0 and no slot holds a
        // value.
        unsafe { buf.free() };
    }
}

impl<T: Discard> Deque<T> {
    /// Throws away the values from `n` places from the front on, if there
    /// are any, so it holds at most `n`. It's `pop_back` until then.
    export fn truncate(&mut self, n: usize)
    ensures
        self.len() <= n,
        self.capacity() == old(self.capacity()),
    {
        while self.len > n invariant self.capacity() == old(self.capacity()) {
            self.pop_back();
        }
    }

    /// Throws all its values away, keeping the buffer for more.
    export fn clear(&mut self) ensures self.len() == 0, self.capacity() == old(self.capacity()) {
        self.truncate(0)
    }
}

impl<T: Eq> Deque<T> {
    /// Is one of its values equal to `x`?
    export fn contains(&self, x: &T) -> bool ends {
        let (a, b) = self.as_slices();
        a.contains(x) || b.contains(x)
    }
}

/// What `iter` gives: a reference to each value of the two slices
/// `as_slices` gives, `a`'s and then `b`'s. That the two hold no more than
/// a `usize` counts is a refinement, as they're the deque's.
#[derive(Discard, Send where T: Sync, Sync where T: Sync)]
export struct Iter<'a, T> {
    a: &'a [T],
    b: { s: &'a [T] | a.len() + s.len() <= greatest::<usize>() },
}

/// How many values it has yet to give: what's left of the two.
impl<'a, T> BoundedIterator for Iter<'a, T> {
    #[measure]
    fn most(&self) -> usize { self.a.len() + self.b.len() }
}

/// And no fewer.
impl<'a, T> ExactSizeIterator for Iter<'a, T> {}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    effect e = {};

    fn next(&mut self) -> Option<&'a T> ends {
        let a: &'a [T] = self.a;
        let n = a.len();
        if n > 0 {
            self.a = a.slice(1..n);
            return Some(&a[0]);
        }
        let b: &'a [T] = self.b;
        let m = b.len();
        if m == 0 {
            return None;
        }
        self.b = b.slice(1..m);
        Some(&b[0])
    }
}

/// From the back: `b`'s values back to front, then `a`'s.
impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    fn next_back(&mut self) -> Option<&'a T> ends {
        let b: &'a [T] = self.b;
        let m = b.len();
        if m > 0 {
            self.b = b.slice(0..m - 1);
            return Some(&b[m - 1]);
        }
        let a: &'a [T] = self.a;
        let n = a.len();
        if n == 0 {
            return None;
        }
        self.a = a.slice(0..n - 1);
        Some(&a[n - 1])
    }
}

/// `for x in &d`: a reference to each of its values, front to back, as
/// `d.iter()` gives.
impl<'a, T> IntoIterator for &'a Deque<T> {
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> { it: Iter<'a, T> | it.len() == self.len() } ends { self.iter() }
}

/// `for x in d`: its values, front to back, taken out of it. What the loop
/// leaves, by `break`, is dropped with the iterator.
impl<T> IntoIterator for Deque<T> {
    type IntoIter = IntoIter<T>;

    fn into_iter(self) -> { it: IntoIter<T> | it.len() == self.len() } ends { IntoIter { d: self } }
}

/// What `for x in d` goes through: the values of a deque it took, each
/// taken out of it in turn, from the front, or from the back by
/// `next_back`.
#[derive(Discard where T: Discard, Send where T: Send, Sync where T: Sync)]
export struct IntoIter<T> { d: Deque<T> }

/// How many values it has yet to give: those left in the deque.
impl<T> BoundedIterator for IntoIter<T> {
    #[measure]
    fn most(&self) -> usize { self.d.len() }
}

/// And no fewer.
impl<T> ExactSizeIterator for IntoIter<T> {}

impl<T> Iterator for IntoIter<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> ends { self.d.pop_front() }
}

impl<T> DoubleEndedIterator for IntoIter<T> {
    fn next_back(&mut self) -> Option<T> ends { self.d.pop_back() }
}

/// One that's given all its values holds none, whatever they are: so a
/// `for` over a deque of values that aren't `Discard` uses its iterator up
/// when it runs to its end (docs/80-discard-when.md).
impl<T> Discard for { it: IntoIter<T> | it.len() == 0 } {
    fn discard(self) {
        let IntoIter { d: _empty } = self;
    }
}

/// A deque of an iterator's values, in order, front to back: what
/// `it.collect()` makes, where it's a deque.
impl<T> FromIterator for Deque<T> {
    type Item = T;
    effect e = alloc;

    fn empty() -> Deque<T> ends { Deque::new() }

    #[blame_caller]
    fn push(&mut self, x: T) with alloc { self.push_back(x) }
}

/// Drops its values, front to back, and gives the buffer back.
impl<T: Discard> Discard for Deque<T> {
    fn discard(self) { self.free_with(|_x| {}) }
}

/// An empty one holds no values, whatever they'd be: it only gives the
/// buffer back. So a deque of values that aren't `Discard` may be dropped
/// where it's known to be empty (docs/80-discard-when.md).
impl<T> Discard for { d: Deque<T> | d.len() == 0 } {
    fn discard(self) ends {
        let Deque { buf, head: _, len: _ } = self;
        // SAFETY: `len == 0`, so no slot holds a value.
        unsafe { buf.free() };
    }
}

/// Deques are equal when their values are, one by one, front to back.
impl<T: Eq> Eq for Deque<T> {
    fn eq(&self, other: &Deque<T>) -> bool ends {
        if self.len != other.len {
            return false;
        }
        let mut theirs = other.iter();
        for x in self.iter() {
            match theirs.next() {
                Some(y) => {
                    if !(x == y) {
                        return false;
                    }
                },
                None => return false,
            }
        }
        true
    }
}

/// Its values, front to back, in brackets, as a list's: `[1, 2, 3]`.
impl<T: Debug> Debug for Deque<T> {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        w.write_char('[')?;
        let mut first = true;
        for x in self.iter() {
            if !first {
                w.write_str(", ")?;
            }
            first = false;
            Debug::fmt(x, w)?;
        }
        w.write_char(']')
    }
}
