//! Iterating.

use crate::num::greatest;
use crate::option::Option;

/// What gives values one at a time, as a `for` loop takes them.
///
/// ```
/// use alloc::list::List;
///
/// let words = ["fig", "apple", "kiwi"];
/// let long = words.as_slice().iter().filter(|w| w.len() > 3);
/// let lengths: List<usize> = long.map(|w| w.len()).collect();
/// assert_eq(lengths.as_slice(), [5, 4].as_slice());
/// ```
export trait Iterator {
    /// What it gives.
    type Item;

    /// What getting the next value may do.
    effect e;

    /// The next value, or `None` when there are no more.
    fn next(&mut self) -> Option<Self::Item> with Self::e;

    /// Gives `f` of each value. Nothing is called until it's iterated.
    fn map<U, F: FnMut(Self::Item) -> U>(self, f: F) -> Map<Self, F> ends { Map { iter: self, f } }

    /// The values `p` says `true` of, throwing the rest away. `p` takes each
    /// by `&`, for as long as the call, so `|x: &i64| *x > 0` will do.
    fn filter<P: FnMut(&Self::Item) -> bool>(self, p: P) -> Filter<Self, P>
    ends
    where
        Self::Item: Discard,
    { Filter { iter: self, p } }

    /// `f(..f(f(init, a), b).., z)` of the values `a`, `b`, .. `z`. It
    /// throws itself, and `f`, away at the end.
    ///
    /// ```
    /// let xs = [3u32, 4, 5];
    /// let sum = xs.as_slice().iter().fold(0u64, |sum, x| checked_add(sum, *x as u64).unwrap());
    /// assert_eq(&sum, &12);
    /// ```
    #[blame_caller]
    fn fold<B, F: FnMut(B, Self::Item) -> B + Discard>(mut self, init: B, mut f: F) -> B
    with {Self::e, F::e}
    where
        Self: Discard,
    {
        let mut acc = init;
        loop {
            match self.next() {
                Some(x) => acc = f(acc, x),
                None => return acc,
            }
        }
    }

    /// Each value with its index, counting from 0: `(0, a)`, `(1, b)`, ..
    /// Counting past the greatest `usize` panics, which one that says how
    /// many it has at most, a `BoundedIterator`, can't.
    ///
    /// ```
    /// let xs = ['a', 'b'];
    /// for (i, x) in xs.as_slice().iter().enumerate() {
    ///     assert_eq(&xs[i], x);
    /// }
    /// ```
    fn enumerate(self) -> { e: Enumerate<Self> | e.index() == 0 } ends {
        Enumerate { iter: self, next: 0 }
    }

    /// A value of each, in pairs, `(a, x)`, `(b, y)`, .., until either runs
    /// out. A value of `self`'s with none of `other`'s to go with it is
    /// thrown away, so those must be `Discard`.
    ///
    /// ```
    /// let (names, ages) = (["ada", "grace"], [36u8, 45]);
    /// let mut pairs = names.as_slice().iter().zip(ages.as_slice().iter());
    /// assert_eq(&pairs.next(), &Some((&"ada", &36)));
    /// ```
    fn zip<J: Iterator>(self, other: J) -> Zip<Self, J> ends where Self::Item: Discard {
        Zip { a: self, b: other }
    }

    /// Its values, then `other`'s: `a.chain(b)` gives what `a` gives until
    /// it gives `None`, and then what `b` gives. Once `self` has given
    /// `None` it's asked for no more, nor `other` once it has, from the
    /// back. It's no `BoundedIterator`, as the two together may have more
    /// values than a `usize` can count.
    ///
    /// ```
    /// let mut it = "a".chars().chain("bc".chars());
    /// assert_eq(&it.next(), &Some('a'));
    /// assert_eq(&it.next(), &Some('b'));
    /// ```
    fn chain<J: Iterator<Item = Self::Item>>(self, other: J) -> Chain<Self, J> ends {
        Chain { a: self, b: other, a_done: false, b_done: false }
    }

    /// The values after the first `n`, which are thrown away, so they must
    /// be `Discard`.
    fn skip(self, n: usize) -> Skip<Self> ends where Self::Item: Discard { Skip { iter: self, n } }

    /// The first `n` values, or all of them if there are fewer. Once it has
    /// given `n`, it asks for no more.
    ///
    /// ```
    /// let mut it = "abc".chars().take(2);
    /// assert_eq(&it.next(), &Some('a'));
    /// assert_eq(&it.next(), &Some('b'));
    /// assert_eq(&it.next(), &None);
    /// ```
    fn take(self, n: usize) -> Take<Self> ends { Take { iter: self, n } }

    /// How many values there are, throwing each away. Counting past the
    /// greatest `usize` panics, which one that says how many it has at
    /// most, a `BoundedIterator`, can't.
    #[blame_caller]
    fn count(self) -> usize
    with {Self::e, panic unless Self: BoundedIterator}
    where
        Self: Discard,
        Self::Item: Discard,
    {
        let mut n = 0;
        for _x in it: self
            invariant n + it.most() <= greatest::<usize>() where Self: BoundedIterator
        {
            n = n + 1;
        }
        n
    }

    /// Whether `p` says `true` of any value. It stops at the first it does,
    /// leaving the rest to iterate, and is `false` of none.
    ///
    /// ```
    /// assert("a1".chars().any(|c| c.is_ascii_digit()));
    /// assert(!"ab".chars().any(|c| c.is_ascii_digit()));
    /// ```
    #[blame_caller]
    fn any<P: FnMut(Self::Item) -> bool + Discard>(&mut self, mut p: P) -> bool
    with {Self::e, P::e}
    {
        loop {
            match self.next() {
                Some(x) => {
                    if p(x) {
                        return true;
                    }
                },
                None => return false,
            }
        }
    }

    /// Whether `p` says `true` of every value. It stops at the first it
    /// doesn't, leaving the rest to iterate, and is `true` of none.
    #[blame_caller]
    fn all<P: FnMut(Self::Item) -> bool + Discard>(&mut self, mut p: P) -> bool
    with {Self::e, P::e}
    {
        loop {
            match self.next() {
                Some(x) => {
                    if !p(x) {
                        return false;
                    }
                },
                None => return true,
            }
        }
    }

    /// Its values back to front, of an iterator that can give them from
    /// the back (`DoubleEndedIterator`).
    ///
    /// ```
    /// let mut n = 3u8;
    /// for i in (0..3u8).rev() {
    ///     n -= 1;
    ///     assert_eq(&i, &n);
    /// }
    /// ```
    fn rev(self) -> Rev<Self> ends where Self: DoubleEndedIterator { Rev { iter: self } }

    /// Its values, put in a collection `C` that's made of them, in order:
    /// `it.collect::<List<u8>>()`, or with the type said where it goes,
    /// `let l: List<u8> = it.collect();`.
    ///
    /// ```
    /// use alloc::list::List;
    /// use alloc::string::String;
    ///
    /// let l: List<char> = "abc".chars().collect();
    /// assert_eq(l.as_slice(), ['a', 'b', 'c'].as_slice());
    /// let s: String = l.iter().map(|c| c.to_ascii_uppercase()).collect();
    /// assert_eq(s.as_str(), "ABC");
    /// ```
    #[blame_caller]
    fn collect<C: FromIterator<Item = Self::Item>>(self) -> C
    with {Self::e, C::e}
    where
        Self: Discard,
    {
        let mut c = C::empty();
        for x in self {
            c.push(x);
        }
        c
    }
}

/// An iterator that can also give its values from the back: what's left
/// is what's between the two ends, and each value is given once, from
/// whichever end gets to it first.
export trait DoubleEndedIterator: Iterator {
    /// The last value left, or `None` when there are no more.
    fn next_back(&mut self) -> Option<Self::Item> with Self::e;
}

/// An iterator that knows how many values it has yet to give at most, its
/// `most`: each value `next` gives takes at least one off, and it never
/// grows. So a count of what it gives can't pass the greatest `usize`,
/// and `count` of one can't panic. That's a *law* of `next`, and of
/// `next_back` of a double-ended one, which every type implementing both
/// keeps: each impl is checked to, against the body of its `next`
/// (docs/88-iterator-laws.md, docs/92-where-a-bound-holds.md).
///
/// `most` is a measure, so refinements can say it: `for x in it: e
/// invariant n + it.most() <= cap` bounds what's been counted.
export trait BoundedIterator: Iterator {
    /// How many values it has yet to give, at most.
    #[measure]
    fn most(&self) -> usize;

    /// Each value it gives takes at least one off `most`, which never
    /// grows.
    law fn next(
        &mut self,
    ) -> { r: Option<Self::Item> | !r.is_some() || self.most() < old(self.most()) }
    with Self::e
    ensures
        self.most() <= old(self.most());

    /// From the back too, of one that's double-ended.
    law fn next_back(
        &mut self,
    ) -> { r: Option<Self::Item> | !r.is_some() || self.most() < old(self.most()) }
    with Self::e
    where
        Self: DoubleEndedIterator,
    ensures
        self.most() <= old(self.most());

    /// `f` of each: as many.
    law fn map<U, F: FnMut(Self::Item) -> U>(
        self,
        f: F,
    ) -> { m: Map<Self, F> | m.most() == self.most() };

    /// Those `p` keeps: at most as many as it has.
    law fn filter<P: FnMut(&Self::Item) -> bool>(
        self,
        p: P,
    ) -> { f: Filter<Self, P> | f.most() == self.most() } where Self::Item: Discard;

    /// Each with its index: as many.
    law fn enumerate(self) -> { e: Enumerate<Self> | e.most() == self.most() };

    /// The first `n`: that many, or as many as it has, if that's fewer.
    law fn take(
        self,
        n: usize,
    ) -> { t: Take<Self> | (t.most() == n && n <= self.most()) || (t.most() == self.most() && self.most() <= n) };

    /// Back to front: as many.
    law fn rev(self) -> { r: Rev<Self> | r.most() == self.most() } where Self: DoubleEndedIterator;
}

/// An iterator that knows exactly how many values it has yet to give, its
/// `len`, which is its `most`: each value `next` gives takes one off, and
/// it gives `None` only when there are none, so code generic in it can
/// count what it's been through. So can code given one of a double-ended
/// one, from either end. That's a law too (docs/88-iterator-laws.md).
///
/// `len` is a measure, so refinements can say it: `for x in it: s.iter()
/// invariant n + it.len() == s.len()` counts what it's been through.
export trait ExactSizeIterator: BoundedIterator {
    /// How many values it has yet to give: its `most`, exactly.
    #[measure]
    fn len(&self) -> usize { self.most() }

    /// Each value it gives takes one off `len`, and it gives `None` only at
    /// `0`, where `len` stays.
    law fn next(&mut self) -> { r: Option<Self::Item> | r.is_some() == (old(self.len()) > 0) }
    with Self::e
    ensures
        self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0);

    /// From the back too, of one that's double-ended.
    law fn next_back(&mut self) -> { r: Option<Self::Item> | r.is_some() == (old(self.len()) > 0) }
    with Self::e
    where
        Self: DoubleEndedIterator,
    ensures
        self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0);
}

/// What a `for` loop can go through: `for x in c` takes the values of
/// `c.into_iter()`. Every iterator is one, as it is, and so are references
/// to a collection, which give references to its values: `for x in &l`.
export trait IntoIterator {
    /// The iterator it becomes.
    type IntoIter: Iterator;

    /// It, as an iterator.
    fn into_iter(self) -> Self::IntoIter;
}

/// What can be made of an iterator's values, one at a time, as
/// `Iterator::collect` makes it: a list of its values, a string of its
/// characters.
export trait FromIterator {
    /// What it's made of.
    type Item;

    /// What making one, and putting a value in, may do: `alloc`, of a
    /// list.
    effect e;

    /// One with nothing in it.
    fn empty() -> Self with Self::e;

    /// Puts `x` in, after what was put in before.
    fn push(&mut self, x: Self::Item) with Self::e;
}

/// An iterator is iterated as it is.
impl<I: Iterator> IntoIterator for I {
    type IntoIter = I;

    fn into_iter(self) -> I ends { self }
}

/// Iterating through a mutable reference iterates what it points to, which
/// is still there afterwards: `for x in &mut it`.
impl<'a, I: Iterator> Iterator for &'a mut I {
    type Item = I::Item;
    effect e = I::e;

    #[blame_caller]
    fn next(&mut self) -> Option<I::Item> with I::e ends { (**self).next() }
}

/// What `Iterator::map` gives: `f` of what `iter` does.
#[derive(
    Discard where I: Discard, F: Discard,
    Send where I: Send, F: Send,
    Sync where I: Sync, F: Sync,
)]
export struct Map<I, F> { iter: I, f: F }

/// Its values are `U`s, what `f` gives, which `F`'s bound decides.
impl<U, I: Iterator, F: FnMut(I::Item) -> U> Iterator for Map<I, F> {
    type Item = U;
    effect e = {I::e, F::e};

    #[blame_caller]
    fn next(&mut self) -> Option<U> with {I::e, F::e} {
        match self.iter.next() {
            Some(x) => Some((self.f)(x)),
            None => None,
        }
    }
}

/// From the back too, `f` of each of what `iter` gives from there.
impl<U, I: DoubleEndedIterator, F: FnMut(I::Item) -> U> DoubleEndedIterator for Map<I, F> {
    #[blame_caller]
    fn next_back(&mut self) -> Option<U> with {I::e, F::e} {
        match self.iter.next_back() {
            Some(x) => Some((self.f)(x)),
            None => None,
        }
    }
}

/// As many as `iter` has yet to give, at most: `f` of each.
impl<U, I: BoundedIterator, F: FnMut(I::Item) -> U> BoundedIterator for Map<I, F> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// And no fewer, of one that has no fewer.
impl<U, I: ExactSizeIterator, F: FnMut(I::Item) -> U> ExactSizeIterator for Map<I, F> {}

/// What `Iterator::filter` gives: the values of `iter` that `p` says `true`
/// of.
#[derive(
    Discard where I: Discard, P: Discard,
    Send where I: Send, P: Send,
    Sync where I: Sync, P: Sync,
)]
export struct Filter<I, P> { iter: I, p: P }

/// `next` throws away what `p` doesn't keep, so those must be `Discard`.
impl<I: Iterator, P: FnMut(&I::Item) -> bool> Iterator for Filter<I, P> where I::Item: Discard {
    type Item = I::Item;
    effect e = {I::e, P::e};

    #[blame_caller]
    fn next(&mut self) -> Option<I::Item> with {I::e, P::e} {
        loop invariant self.iter.most() <= old(self.iter.most()) where I: BoundedIterator {
            match self.iter.next() {
                Some(x) => {
                    if (self.p)(&x) {
                        return Some(x);
                    }
                },
                None => return None,
            }
        }
    }
}

/// At most as many as `iter` has yet to give: those `p` keeps.
impl<I: BoundedIterator, P: FnMut(&I::Item) -> bool> BoundedIterator for Filter<I, P>
where
    I::Item: Discard,
{
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// What `Iterator::enumerate` gives: each value of `iter`, with its index,
/// `next` the one after the last. Of an iterator that says how many values
/// it has at most, the index and those are never more than a `usize`
/// holds, so the index can't overflow (docs/93-invariants-where.md).
#[derive(Discard where I: Discard, Send where I: Send, Sync where I: Sync)]
export struct Enumerate<I> {
    iter: I,
    next: { n: usize | n + iter.most() <= greatest::<usize>() where I: BoundedIterator },
}

impl<I: Iterator> Enumerate<I> {
    /// The index of the next value it gives.
    #[measure]
    export fn index(&self) -> usize { self.next }
}

/// Counting past the greatest `usize` panics, which it can't of a bounded
/// iterator: `next` says so. The index it gives is `index()`, which goes
/// up by one with each value it gives, so of a bounded iterator `index()`
/// and `most()` together never grow, and every index it gives is less than
/// what `iter` had at most at the start (docs/117-what-enumerate-counts.md).
impl<I: Iterator> Iterator for Enumerate<I> {
    type Item = (usize, I::Item);
    effect e = {I::e, panic unless I: BoundedIterator};

    #[blame_caller]
    fn next(
        &mut self,
    ) -> { r: Option<{ p: Self::Item | p.0 == old(self.index()) }> | r.is_some() == (self.index() > old(self.index())) }
    with {I::e, panic unless I: BoundedIterator} ends
    ensures
        self.index() <= old(self.index()) + 1,
    {
        match self.iter.next() {
            Some(x) => {
                let i = self.next;
                self.next = i + 1;
                Some((i, x))
            },
            None => None,
        }
    }
}

/// As many as `iter` has yet to give, at most, each with its index.
impl<I: BoundedIterator> BoundedIterator for Enumerate<I> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// And no fewer, of one that has no fewer.
impl<I: ExactSizeIterator> ExactSizeIterator for Enumerate<I> {}

/// What `Iterator::zip` gives: a value of `a` and one of `b`, in pairs.
#[derive(
    Discard where A: Discard, B: Discard,
    Send where A: Send, B: Send,
    Sync where A: Sync, B: Sync,
)]
export struct Zip<A, B> { a: A, b: B }

/// `next` throws away a value of `a`'s when `b` has run out, so those must
/// be `Discard`.
impl<A: Iterator, B: Iterator> Iterator for Zip<A, B> where A::Item: Discard {
    type Item = (A::Item, B::Item);
    effect e = {A::e, B::e};

    #[blame_caller]
    fn next(&mut self) -> Option<(A::Item, B::Item)> with {A::e, B::e} ends {
        match self.a.next() {
            Some(x) => match self.b.next() {
                Some(y) => Some((x, y)),
                None => None,
            },
            None => None,
        }
    }
}

/// As many as the shorter of `a` and `b` has yet to give, at most: `next`
/// stops at that one's end.
impl<A: BoundedIterator, B: BoundedIterator> BoundedIterator for Zip<A, B> where A::Item: Discard {
    #[measure]
    fn most(&self) -> usize {
        if self.a.most() <= self.b.most() { self.a.most() } else { self.b.most() }
    }
}

/// And no fewer, of two that have no fewer.
impl<A: ExactSizeIterator, B: ExactSizeIterator> ExactSizeIterator for Zip<A, B>
where
    A::Item: Discard,
{}

/// What `Iterator::chain` gives: the values of `a`, then those of `b`.
/// `a_done` says `a` has given `None`, so `next` asks `b`; `b_done` says
/// `b` has given `None` from the back, so `next_back` asks `a`.
#[derive(
    Discard where A: Discard, B: Discard,
    Send where A: Send, B: Send,
    Sync where A: Sync, B: Sync,
)]
export struct Chain<A, B> { a: A, b: B, a_done: bool, b_done: bool }

impl<A: Iterator, B: Iterator<Item = A::Item>> Iterator for Chain<A, B> {
    type Item = A::Item;
    effect e = {A::e, B::e};

    #[blame_caller]
    fn next(&mut self) -> Option<A::Item> with {A::e, B::e} ends {
        if !self.a_done {
            match self.a.next() {
                Some(x) => return Some(x),
                None => self.a_done = true,
            }
        }
        if self.b_done { None } else { self.b.next() }
    }
}

/// From the back, `b`'s values, then `a`'s.
impl<
    A: DoubleEndedIterator,
    B: DoubleEndedIterator<Item = A::Item>,
> DoubleEndedIterator for Chain<A, B> {
    #[blame_caller]
    fn next_back(&mut self) -> Option<A::Item> with {A::e, B::e} ends {
        if !self.b_done {
            match self.b.next_back() {
                Some(x) => return Some(x),
                None => self.b_done = true,
            }
        }
        if self.a_done { None } else { self.a.next_back() }
    }
}

/// An iterator of one value, `v`, and then none: what `once` gives.
#[derive(Discard where T: Discard, Send where T: Send, Sync where T: Sync)]
export struct Once<T> { v: Option<T> }

/// An iterator that gives `v`, and then no more: `it.chain(once(x))` is
/// `it` with `x` after it.
export fn once<T>(v: T) -> { o: Once<T> | o.len() == 1 } ends { Once { v: Some(v) } }

impl<T> Iterator for Once<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> ends { self.v.take() }
}

/// From the back, the same one value.
impl<T> DoubleEndedIterator for Once<T> {
    fn next_back(&mut self) -> Option<T> ends { self.v.take() }
}

/// One value, until it's given, and then none.
impl<T> BoundedIterator for Once<T> {
    #[measure]
    fn most(&self) -> usize {
        if self.v.is_some() { 1 } else { 0 }
    }
}

/// And no fewer.
impl<T> ExactSizeIterator for Once<T> {}

/// What `Iterator::skip` gives: the values of `iter` after the first `n`
/// left to skip.
#[derive(Discard where I: Discard, Send where I: Send, Sync where I: Sync)]
export struct Skip<I> { iter: I, n: usize }

impl<I: Iterator> Iterator for Skip<I> where I::Item: Discard {
    type Item = I::Item;
    effect e = I::e;

    #[blame_caller]
    fn next(&mut self) -> Option<I::Item> with I::e {
        while self.n > 0
            invariant self.most() <= old(self.most()) where I: BoundedIterator
            invariant self.len() == old(self.len()) where I: ExactSizeIterator
        {
            if self.iter.next().is_none() {
                return None;
            }
            self.n = self.n - 1;
        }
        self.iter.next()
    }
}

/// As many as `iter` has yet to give, at most, less the `n` left to skip:
/// none, if that's more.
impl<I: BoundedIterator> BoundedIterator for Skip<I> where I::Item: Discard {
    #[measure]
    fn most(&self) -> usize {
        if self.iter.most() >= self.n { self.iter.most() - self.n } else { 0 }
    }
}

/// And no fewer, of one that has no fewer.
impl<I: ExactSizeIterator> ExactSizeIterator for Skip<I> where I::Item: Discard {}

/// What `Iterator::take` gives: the values of `iter`, `n` more at most.
#[derive(Discard where I: Discard, Send where I: Send, Sync where I: Sync)]
export struct Take<I> { iter: I, n: usize }

impl<I: Iterator> Iterator for Take<I> {
    type Item = I::Item;
    effect e = I::e;

    #[blame_caller]
    fn next(&mut self) -> Option<I::Item> with I::e ends {
        if self.n == 0 {
            return None;
        }
        self.n = self.n - 1;
        self.iter.next()
    }
}

/// As many as `iter` has yet to give, at most, or the `n` left to take, if
/// that's fewer.
impl<I: BoundedIterator> BoundedIterator for Take<I> {
    #[measure]
    fn most(&self) -> usize {
        if self.iter.most() >= self.n { self.n } else { self.iter.most() }
    }
}

/// And no fewer, of one that has no fewer.
impl<I: ExactSizeIterator> ExactSizeIterator for Take<I> {}

/// What `Iterator::rev` gives: the values of `iter`, back to front.
#[derive(Discard where I: Discard, Send where I: Send, Sync where I: Sync)]
export struct Rev<I> { iter: I }

impl<I: DoubleEndedIterator> Iterator for Rev<I> {
    type Item = I::Item;
    effect e = I::e;

    #[blame_caller]
    fn next(&mut self) -> Option<I::Item> with I::e ends { self.iter.next_back() }
}

impl<I: DoubleEndedIterator> DoubleEndedIterator for Rev<I> {
    #[blame_caller]
    fn next_back(&mut self) -> Option<I::Item> with I::e ends { self.iter.next() }
}

/// As many as `iter` has yet to give, at most, from the other end: which
/// it takes one off of each, as its `next_back` does, being double-ended.
impl<I: DoubleEndedIterator + BoundedIterator> BoundedIterator for Rev<I> {
    #[measure]
    fn most(&self) -> usize { self.iter.most() }
}

/// And no fewer, of one that has no fewer.
impl<I: DoubleEndedIterator + ExactSizeIterator> ExactSizeIterator for Rev<I> {}
