//! Slices: values one after another in memory, seen through a reference.

use crate::cmp::{Ord, Ordering};
use crate::iter::{BoundedIterator, DoubleEndedIterator, ExactSizeIterator, IntoIterator, Iterator};
use crate::mem;
use crate::mem::{Copy, Plain};
use crate::num::Float;
use crate::ops::{FnMut, Range};
use crate::option::Option;
use crate::slice::sort::{By, Least, sort};

mod sort;

/// `[T]`: some number of `T`s one after another, seen through a reference,
/// `&[T]` or `&mut [T]`, which knows how many. A slice is never a value of
/// its own, so a type parameter never stands for one.
///
/// What's trusted is its intrinsics: each checks the index it's given
/// against the slice's length, so none has an obligation, and
/// `split_at_mut` gives two slices that share no values. The rest is safe
/// code over them.
impl<T> [T] {
    /// How many values it has. It's a measure, so refinements can say it:
    /// `i: { i: usize | i < s.len() }`. It's of the reference, which knows
    /// it, so nothing written through a `&mut [T]` changes it.
    ///
    /// It's at most the greatest `isize`, as every value takes a byte or
    /// more and nothing in memory takes more than that: so `i + 1` of an
    /// `i <= s.len()` fits, and the sum of two lengths does.
    #[intrinsic]
    #[measure]
    export fn len(&self) -> { n: usize | n <= crate::num::greatest::<isize>() };

    /// Has it none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// The value at `i`, which is less than `len()`, so there's one: `s[i]`
    /// is `*s.index(i)`.
    #[intrinsic]
    export fn index(&self, i: { i: usize | i < self.len() }) -> &T ends;

    /// The value at `i`, which is less than `len()`, to change: `s[i] = v`
    /// is `*s.index_mut(i) = v`.
    #[intrinsic]
    export fn index_mut(&mut self, i: { i: usize | i < self.len() }) -> &mut T ends;

    /// The value at `i`, or `None` if there's none: if `i` isn't less than
    /// `len()`, as its result says.
    ///
    /// ```
    /// let xs = [1u8, 2, 3];
    /// assert_eq(&xs.as_slice().get(0), &Some(&1));
    /// assert_eq(&xs.as_slice().get(3), &None);
    /// ```
    #[intrinsic]
    export fn get(&self, i: usize) -> { r: Option<&T> | r.is_some() == (i < self.len()) } ends;

    /// The value at `i`, to change, or `None` if there's none.
    #[intrinsic]
    export fn get_mut(
        &mut self,
        i: usize,
    ) -> { r: Option<&mut T> | r.is_some() == (i < self.len()) } ends;

    /// The first value, or `None` if it's empty: so a `Some` says it isn't.
    export fn first(&self) -> { r: Option<&T> | r.is_some() == (self.len() > 0) } ends {
        self.get(0)
    }

    /// The last value, or `None` if it's empty: so a `Some` says it isn't.
    export fn last(&self) -> { r: Option<&T> | r.is_some() == (self.len() > 0) } ends {
        let n = self.len();
        if n == 0 { None } else { self.get(n - 1) }
    }

    /// The values before index `mid`, which is at most `len()`, and those
    /// from it on: `split_at` and `slice` are safe code over it, and
    /// `Float::sum`.
    #[intrinsic]
    pub fn cut<'a>(
        &'a self,
        mid: { m: usize | m <= self.len() },
    ) -> { s: (&'a [T], &'a [T]) | s.0.len() == mid && s.1.len() + mid == self.len() } ends;

    /// The values before index `mid`, which is at most `len()`, and those
    /// from it on, each to change. They share no values, so both can be
    /// changed at once.
    #[intrinsic]
    fn cut_mut<'a>(
        &'a mut self,
        mid: { m: usize | m <= self.len() },
    ) -> { s: (&'a mut [T], &'a mut [T]) | s.0.len() == mid && s.1.len() + mid == self.len() } ends;

    /// The values before index `mid` and those from it on, or `None` if
    /// `mid` is more than `len()`.
    ///
    /// ```
    /// let xs = [1u8, 2, 3];
    /// let Some((first, rest)) = xs.as_slice().split_at(1) else { panic("it has 3") };
    /// assert_eq(first, [1].as_slice());
    /// assert_eq(rest, [2, 3].as_slice());
    /// ```
    export fn split_at<'a>(
        &'a self,
        mid: usize,
    ) -> Option<{ s: (&'a [T], &'a [T]) | s.0.len() == mid && s.1.len() + mid == self.len() }>
    ends
    {
        if mid <= self.len() { Some(self.cut(mid)) } else { None }
    }

    /// The values before index `mid` and those from it on, each to change,
    /// or `None` if `mid` is more than `len()`. They share no values, so
    /// both can be changed at once.
    export fn split_at_mut<'a>(
        &'a mut self,
        mid: usize,
    ) -> Option<
        { s: (&'a mut [T], &'a mut [T]) | s.0.len() == mid && s.1.len() + mid == self.len() },
    > ends {
        if mid <= self.len() { Some(self.cut_mut(mid)) } else { None }
    }

    /// The values from index `r.start()` up to, not including, `r.end()`:
    /// `s.slice(1..3)` is the second and the third. The range is in it, so
    /// they're there.
    ///
    /// ```
    /// let xs = ['a', 'b', 'c', 'd'];
    /// assert_eq(xs.as_slice().slice(1..3), ['b', 'c'].as_slice());
    /// ```
    export fn slice<'a>(
        &'a self,
        r: { r: Range<usize> | r.start() <= r.end() && r.end() <= self.len() },
    ) -> { t: &'a [T] | t.len() + r.start() == r.end() } ends {
        let head: &'a [T] = self.cut(r.end()).0;
        head.cut(r.start()).1
    }

    /// The values from index `r.start()` up to, not including, `r.end()`,
    /// to change.
    export fn slice_mut<'a>(
        &'a mut self,
        r: { r: Range<usize> | r.start() <= r.end() && r.end() <= self.len() },
    ) -> { t: &'a mut [T] | t.len() + r.start() == r.end() } ends {
        let head: &'a mut [T] = self.cut_mut(r.end()).0;
        head.cut_mut(r.start()).1
    }

    /// Swaps the values at `i` and `j`, which are less than `len()`, as
    /// `s[i]` is. It's `cut_mut` between them, so safe code.
    ///
    /// ```
    /// let mut xs = ['a', 'b', 'c'];
    /// xs.as_mut_slice().swap(0, 2);
    /// assert_eq(&xs, &['c', 'b', 'a']);
    /// ```
    export fn swap(&mut self, i: { i: usize | i < self.len() }, j: { j: usize | j < self.len() })
    ends
    {
        if i == j {
            return;
        }
        let lo = if i < j { i } else { j };
        let hi = if i < j { j } else { i };
        let (head, tail) = self.cut_mut(hi);
        mem::swap(&mut head[lo], &mut tail[0]);
    }

    /// Its values, by reference, front to back.
    export fn iter(&self) -> { it: Iter<T> | it.len() == self.len() } ends { Iter { rest: self } }

    /// Its values, to change, front to back.
    export fn iter_mut(&mut self) -> { it: IterMut<T> | it.len() == old(self.len()) } ends {
        IterMut { rest: self }
    }

    /// Puts its values in the order `f` says, those it says are `Equal` in
    /// the order they were in: `s.sort_by(|a, b| b.cmp(a))` is greatest
    /// first, and `s.sort_by(|a, b| a.total_cmp(b))` sorts floats.
    ///
    /// It allocates nothing. Of an `f` that isn't an order, as one that says
    /// that `a` goes before `b` and `b` before `a`, they're all there still,
    /// in some order.
    ///
    /// ```
    /// let mut xs = [2u8, 3, 1];
    /// xs.as_mut_slice().sort_by(|a, b| b.cmp(a));
    /// assert_eq(&xs, &[3, 2, 1]);
    /// ```
    #[blame_caller]
    export fn sort_by<F: FnMut(&T, &T) -> Ordering + Discard>(&mut self, f: F) with F::e {
        let mut o: By<T, F> = By { f };
        sort(self, &mut o);
    }

    /// Puts its values in the order of what `f` gives of each, least first,
    /// those of equal keys in the order they were in:
    /// `s.sort_by_key(|w| w.len())`. It asks `f` each time it compares two,
    /// so an `f` that takes long is better asked once, and the keys kept.
    #[blame_caller]
    export fn sort_by_key<K: Ord + Discard, F: FnMut(&T) -> K + Discard>(&mut self, mut f: F)
    with F::e
    { self.sort_by(|a, b| f(a).cmp(&f(b))) }
}

impl<T: Ord> [T] {
    /// Puts its values in order, least first, those that are equal in the
    /// order they were in. It allocates nothing: it's a merge sort of the
    /// slice where it is (docs/140-sorting.md).
    ///
    /// ```
    /// let mut xs = ["b", "c", "a"];
    /// xs.as_mut_slice().sort();
    /// assert_eq(&xs, &["a", "b", "c"]);
    /// ```
    export fn sort(&mut self) ends {
        let mut o: Least<T> = Least {};
        sort(self, &mut o);
    }
}

impl<T: Copy> [T] {
    /// Copies the values of `src`, which is as long, into it, all at once,
    /// as the machine copies memory: they're `Copy`, so `src` keeps them,
    /// and what was here is nothing to lose. `src` can't be any of this
    /// slice's values, as they're lent `&mut` while it's read.
    #[intrinsic]
    export fn copy_from_slice(&mut self, src: { s: &[T] | s.len() == self.len() }) ends;
}

impl<T: Plain> [T] {
    /// How many bytes its values take: `len()` of `size_of::<T>()`. It's a
    /// measure, so an import lent the slice can say how many bytes C may
    /// read or write of it: `n: { n: usize | n <= s.byte_len() }`. It's of
    /// the reference, as `len()` is.
    #[intrinsic]
    #[measure]
    export fn byte_len(&self) -> usize;
}

impl<F: Float> [F] {
    /// The sum of its values, in lanes that a machine adds side by side:
    /// `F::sum`, which says the order. The same bits on every machine.
    export fn sum(&self) -> F ends { F::sum(self) }

    /// The sum of the products of its values and `other`'s, which is as
    /// long, each product rounded: `F::dot`, in `F::sum`'s order.
    export fn dot(&self, other: { o: &[F] | o.len() == self.len() }) -> F ends {
        F::dot(self, other)
    }
}

impl<T: Eq> [T] {
    /// Is one of its values equal to `x`?
    export fn contains(&self, x: &T) -> bool ends {
        for y in self.iter() {
            if *y == *x {
                return true;
            }
        }
        false
    }
}

/// Slices value by value, the first that differ deciding, and a slice
/// before a longer one it starts: the order of words in a dictionary.
impl<T: Ord> Ord for [T] {
    fn cmp(&self, other: &[T]) -> Ordering ends {
        let n = self.len();
        let m = other.len();
        let mut i = 0usize;
        while i < n && i < m ends by n - i {
            match self[i].cmp(&other[i]) {
                Ordering::Equal => {},
                o => return o,
            }
            i = i + 1;
        }
        n.cmp(&m)
    }
}

/// A slice with no values, of any lifetime: it points at nothing.
#[intrinsic]
export fn empty<'a, T>() -> { s: &'a [T] | s.len() == 0 } ends;

/// A slice with no values, to change, of any lifetime: it points at
/// nothing, so nothing else can see what it does.
#[intrinsic]
export fn empty_mut<'a, T>() -> { s: &'a mut [T] | s.len() == 0 } ends;

/// `for x in s`, for a slice `s`: a reference to each of its values,
/// front to back, as `s.iter()` gives.
impl<'a, T> IntoIterator for &'a [T] {
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> { it: Iter<'a, T> | it.len() == self.len() } ends { self.iter() }
}

/// `for x in s`, for a slice `s` to change: a reference to change each of
/// its values through, front to back, as `s.iter_mut()` gives.
impl<'a, T> IntoIterator for &'a mut [T] {
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> { it: IterMut<'a, T> | it.len() == old(self.len()) } ends {
        self.iter_mut()
    }
}

/// What `iter` gives: a reference to each value of `rest`, front to back.
#[derive(Discard, Send where T: Sync, Sync where T: Sync)]
export struct Iter<'a, T> { rest: &'a [T] }

/// How many values it has yet to give: what's left of the slice.
impl<'a, T> BoundedIterator for Iter<'a, T> {
    #[measure]
    fn most(&self) -> usize { self.rest.len() }
}

/// And no fewer.
impl<'a, T> ExactSizeIterator for Iter<'a, T> {}

/// Safe code over `cut`: each value is the head of what's left, which
/// is one shorter after.
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    effect e = {};

    fn next(&mut self) -> Option<&'a T> ends {
        let rest: &'a [T] = self.rest;
        if rest.len() == 0 {
            return None;
        }
        let (head, tail) = rest.cut(1);
        self.rest = tail;
        Some(&head[0])
    }
}

/// From the back: each value is the tail of what's left.
impl<'a, T> DoubleEndedIterator for Iter<'a, T> {
    fn next_back(&mut self) -> Option<&'a T> ends {
        let rest: &'a [T] = self.rest;
        let n = rest.len();
        if n == 0 {
            return None;
        }
        let (head, tail) = rest.cut(n - 1);
        self.rest = head;
        Some(&tail[0])
    }
}

/// What `iter_mut` gives: a reference to change each value of `rest`,
/// front to back.
#[derive(Discard, Send where T: Send, Sync where T: Sync)]
export struct IterMut<'a, T> { rest: &'a mut [T] }

/// How many values it has yet to give, as `Iter`'s.
impl<'a, T> BoundedIterator for IterMut<'a, T> {
    #[measure]
    fn most(&self) -> usize { self.rest.len() }
}

/// And no fewer.
impl<'a, T> ExactSizeIterator for IterMut<'a, T> {}

/// Safe code over `cut_mut`: it takes what's left out of the iterator,
/// leaving an empty slice, and keeps the tail. So each value it gives is
/// in no slice it has any more, and nothing it gives later can be that
/// value too.
impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    effect e = {};

    fn next(&mut self) -> Option<&'a mut T> ends {
        let mut rest: &'a mut [T] = empty_mut();
        mem::swap(&mut self.rest, &mut rest);
        if rest.len() == 0 {
            self.rest = rest;
            return None;
        }
        let (head, tail) = rest.cut_mut(1);
        self.rest = tail;
        Some(&mut head[0])
    }
}

/// From the back, as `next` from the front: what it gives is in no slice
/// it keeps.
impl<'a, T> DoubleEndedIterator for IterMut<'a, T> {
    fn next_back(&mut self) -> Option<&'a mut T> ends {
        let mut rest: &'a mut [T] = empty_mut();
        mem::swap(&mut self.rest, &mut rest);
        let n = rest.len();
        if n == 0 {
            self.rest = rest;
            return None;
        }
        let (head, tail) = rest.cut_mut(n - 1);
        self.rest = head;
        Some(&mut tail[0])
    }
}

impl<'a, T: Copy> Iter<'a, T> {
    /// Its values copied, not references to them: `a.iter().copied()`.
    export fn copied(self) -> { c: Copied<'a, T> | c.len() == self.len() } ends {
        Copied { iter: self }
    }
}

/// What `Iter::copied` gives: a copy of each value of `iter`.
#[derive(Discard, Send where T: Sync, Sync where T: Sync)]
export struct Copied<'a, T> { iter: Iter<'a, T> }

/// How many values it has yet to give, as `Iter`'s.
impl<'a, T: Copy> BoundedIterator for Copied<'a, T> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// And no fewer.
impl<'a, T: Copy> ExactSizeIterator for Copied<'a, T> {}

impl<'a, T: Copy> Iterator for Copied<'a, T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> ends {
        match self.iter.next() {
            Some(x) => Some(*x),
            None => None,
        }
    }
}

impl<'a, T: Copy> DoubleEndedIterator for Copied<'a, T> {
    fn next_back(&mut self) -> Option<T> ends {
        match self.iter.next_back() {
            Some(x) => Some(*x),
            None => None,
        }
    }
}
