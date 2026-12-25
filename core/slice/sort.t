//! Sorting a slice where it is: a merge sort that allocates nothing (see
//! docs/140-sorting.md).
//!
//! The values only ever change places, by `swap`. So it's safe code, it
//! sorts what can't be copied or thrown away, and whatever the order it's
//! given says, the slice has the values it had.

use crate::cmp::{Ord, Ordering};
use crate::ops::FnMut;

/// What to sort by. It's a trait, not a closure, so that `sort`, which is
/// given none, can say it `ends`.
pub trait Order {
    /// What it orders.
    type Item;

    /// What comparing two may do.
    effect e;

    /// Does `a` go before `b`? Of two that tie, neither does.
    fn before(&mut self, a: &Self::Item, b: &Self::Item) -> bool with Self::e;
}

/// Least first, as `Ord` says.
#[derive(Discard)]
pub struct Least<T> {}

impl<T: Ord> Order for Least<T> {
    type Item = T;
    effect e = {};

    fn before(&mut self, a: &T, b: &T) -> bool ends { *a < *b }
}

/// Least first, as `f` says.
#[derive(Discard where F: Discard)]
pub struct By<T, F> { pub f: F }

impl<T, F: FnMut(&T, &T) -> Ordering> Order for By<T, F> {
    type Item = T;
    effect e = F::e;

    fn before(&mut self, a: &T, b: &T) -> bool with F::e { (self.f)(a, b) == Ordering::Less }
}

/// How many values are sorted by `insert` alone: what was quickest.
const FEW: usize = 16;

/// How many are put among those before them by `insert`, not merged. It's
/// quickest of numbers at 8, by 6%, which asks a third more often, and
/// that costs what takes long to compare.
const FEWER: usize = 4;

/// Puts `s` in order, those that tie as they were: each half, and then
/// the two merged.
pub fn sort<O: Order>(s: &mut [O::Item], o: &mut O) with O::e ends by s.len() {
    let n = s.len();
    if n <= FEW {
        insert(s, 1, o);
        return;
    }
    let mid = n / 2;
    let (left, right) = s.cut_mut(mid);
    sort(left, o);
    sort(right, o);
    // What was in order is left as it is, in time linear in `n`.
    if o.before(&s[mid], &s[mid - 1]) {
        merge(s, mid, o);
    }
}

/// Puts each value from `from` on where it goes among those before it,
/// which are in order: after those it ties with.
fn insert<O: Order>(s: &mut [O::Item], from: { i: usize | i > 0 }, o: &mut O) with O::e ends {
    let n = s.len();
    let mut i = from;
    while i < n invariant i > 0 ends by n - i {
        let mut j = i;
        while j > 0 && o.before(&s[j], &s[j - 1]) invariant j <= i ends by j {
            s.swap(j - 1, j);
            j = j - 1;
        }
        i = i + 1;
    }
}

/// Puts `s` in order, whose first `m` values are, and the rest: Kim and
/// Kutzner's SymMerge.
///
/// Of the values that go in the first half, `lo` are from the first run
/// and the others are the first of the second run. Those are found by a
/// binary search, and trade places with the values of the first run that
/// go in the second half. Then each half is two runs again.
fn merge<O: Order>(s: &mut [O::Item], m: { m: usize | m <= s.len() }, o: &mut O)
with O::e ends by s.len()
{
    let n = s.len();
    if m == 0 || m == n {
        return;
    }
    if n - m <= FEWER {
        insert(s, m, o);
        return;
    }
    let half = n / 2;
    let sum = half + m;
    // `c` of the first run and `half - c` of the second make the first
    // half, for a `c` from `lo` to `hi`. The value at `c` is in it unless
    // the one it'd be in place of, `sum - 1 - c`, goes before it.
    let mut lo = if sum > n { sum - n } else { 0 };
    let mut hi = if m > half { half } else { m };
    while lo < hi invariant lo <= hi && hi <= half && hi <= m && lo + n >= sum ends by hi - lo {
        let c = lo + (hi - lo) / 2;
        if o.before(&s[sum - 1 - c], &s[c]) {
            hi = c;
        } else {
            lo = c + 1;
        }
    }
    let end = sum - lo;
    rotate(s.slice_mut(lo..end), m - lo);
    let (left, right) = s.cut_mut(half);
    merge(left, lo, o);
    merge(right, end - half, o);
}

/// Puts the first `m` values after the others, each part in the order it
/// was in.
fn rotate<T>(s: &mut [T], m: { m: usize | m <= s.len() }) with {} ends {
    let (left, right) = s.cut_mut(m);
    reverse(left);
    reverse(right);
    reverse(s);
}

/// Puts the values back to front.
fn reverse<T>(s: &mut [T]) with {} ends {
    let n = s.len();
    let mut i = 0usize;
    while i < n / 2 ends by n - i {
        s.swap(i, n - 1 - i);
        i = i + 1;
    }
}
