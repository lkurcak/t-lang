//! Arrays: a number of values fixed by their type, inline.

use crate::iter::{BoundedIterator, ExactSizeIterator, IntoIterator, Iterator};
use crate::mem::Copy;
use crate::ops::Range;
use crate::option::Option;
use crate::slice::{Iter, IterMut};

/// `[T; N]`: exactly `N` values of type `T`, one after another, inline,
/// where the array is: in a local, a field, or another array. How many is
/// in its type, so nothing can change it, and `len()` is `N` wherever it's
/// asked.
///
/// What's trusted is its intrinsics: `len`, which is `N`, and `as_slice`
/// and `as_mut_slice`, each a slice of all its values. The rest is safe
/// code over them, and over slices'.
impl<T, const N: usize> [T; N] {
    /// How many values it has: `N`. It's a measure, so refinements can say
    /// it: `i: { i: usize | i < a.len() }`.
    #[intrinsic]
    #[measure]
    export fn len(&self) -> usize;

    /// Has it none?
    #[measure]
    export fn is_empty(&self) -> bool { self.len() == 0 }

    /// All its values, as a slice.
    #[intrinsic]
    export fn as_slice(&self) -> { s: &[T] | s.len() == self.len() } ends;

    /// All its values, as a slice to change them through.
    #[intrinsic]
    export fn as_mut_slice(&mut self) -> { s: &mut [T] | s.len() == old(self.len()) } ends;

    /// The value at `i`, which is less than `len()`, so there's one: `a[i]`
    /// is `*a.index(i)`.
    export fn index(&self, i: { i: usize | i < self.len() }) -> &T ends {
        let s = self.as_slice();
        &s[i]
    }

    /// The value at `i`, which is less than `len()`, to change: `a[i] = v`
    /// is `*a.index_mut(i) = v`.
    export fn index_mut(&mut self, i: { i: usize | i < self.len() }) -> &mut T ends {
        let s = self.as_mut_slice();
        &mut s[i]
    }

    /// Its values from index `r.start()` up to, not including, `r.end()`,
    /// as a slice: `a.slice(1..3)`. The range is in it, so they're there.
    export fn slice<'a>(
        &'a self,
        r: { r: Range<usize> | r.start() <= r.end() && r.end() <= self.len() },
    ) -> { t: &'a [T] | t.len() + r.start() == r.end() } ends { self.as_slice().slice(r) }

    /// Its values from index `r.start()` up to, not including, `r.end()`,
    /// as a slice to change them through.
    export fn slice_mut<'a>(
        &'a mut self,
        r: { r: Range<usize> | r.start() <= r.end() && r.end() <= self.len() },
    ) -> { t: &'a mut [T] | t.len() + r.start() == r.end() } ends {
        self.as_mut_slice().slice_mut(r)
    }

    /// The value at `i`, or `None` if there's none: if `i` isn't less than
    /// `len()`, as its result says.
    export fn get(&self, i: usize) -> { r: Option<&T> | r.is_some() == (i < self.len()) } ends {
        self.as_slice().get(i)
    }

    /// The value at `i`, to change, or `None` if there's none.
    export fn get_mut(&mut self, i: usize) -> Option<&mut T> ends { self.as_mut_slice().get_mut(i) }

    /// Its values, by reference, front to back.
    export fn iter(&self) -> { it: Iter<T> | it.len() == N } ends { self.as_slice().iter() }

    /// Its values, to change, front to back.
    export fn iter_mut(&mut self) -> { it: IterMut<T> | it.len() == N } ends {
        self.as_mut_slice().iter_mut()
    }
}

/// `for x in &a`: a reference to each of its values, front to back.
impl<'a, T, const N: usize> IntoIterator for &'a [T; N] {
    type IntoIter = Iter<'a, T>;

    fn into_iter(self) -> { it: Iter<'a, T> | it.len() == N } ends { self.iter() }
}

/// `for x in &mut a`: a reference to change each of its values through,
/// front to back.
impl<'a, T, const N: usize> IntoIterator for &'a mut [T; N] {
    type IntoIter = IterMut<'a, T>;

    fn into_iter(self) -> { it: IterMut<'a, T> | it.len() == N } ends { self.iter_mut() }
}

/// `for x in a`, for an array of copies: a copy of each of its values,
/// front to back. Taking values out of an array one by one would leave it
/// part full, which nothing here keeps track of, so its values must be
/// `Copy`.
impl<T: Copy, const N: usize> IntoIterator for [T; N] {
    type IntoIter = IntoIter<T, N>;

    fn into_iter(self) -> { it: IntoIter<T, N> | it.len() == N } ends {
        IntoIter { values: self, next: 0 }
    }
}

/// What `for x in a` goes through, for an array `a` of copies: each of its
/// values, front to back, from index `next` on.
#[derive(Copy where T: Copy, Discard where T: Discard)]
export struct IntoIter<T, const N: usize> { values: [T; N], next: { i: usize | i <= values.len() } }

impl<T: Copy, const N: usize> Iterator for IntoIter<T, N> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> ends {
        let i = self.next;
        if i < self.values.len() {
            self.next = i + 1;
            Option::Some(self.values[i])
        } else {
            Option::None
        }
    }
}

/// How many values it has yet to give: those from index `next` on.
impl<T: Copy, const N: usize> BoundedIterator for IntoIter<T, N> {
    #[measure]
    fn most(&self) -> usize { self.values.len() - self.next }
}

/// And no fewer.
impl<T: Copy, const N: usize> ExactSizeIterator for IntoIter<T, N> {}

/// An array whose value at each index `i` is `f(i)`, made front to back:
/// so its values needn't be `Copy`. It does what `f` does.
///
/// ```
/// use core::array::from_fn;
///
/// let squares: [usize; 4] = from_fn(|i| checked_mul(i, i).unwrap());
/// assert_eq(&squares, &[0, 1, 4, 9]);
/// ```
export fn from_fn<T, const N: usize, F: FnMut(usize) -> T + Discard>(f: F) -> [T; N] with F::e {
    let mut f = f;
    from_fn_mut(&mut f)
}

/// `from_fn`, calling `f` where it is: so dropping it is `from_fn`'s, not
/// the intrinsic's.
#[intrinsic]
fn from_fn_mut<T, const N: usize, F: FnMut(usize) -> T>(f: &mut F) -> [T; N] with F::e;
