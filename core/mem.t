//! Moving values around without making or throwing away any, and the two
//! traits that say when a value may be copied or thrown away.

/// Says a type's values may be thrown away, rather than used up: when a
/// variable of it goes out of scope, or is overwritten, or `_` matches it.
/// Without it, a value must be passed on, returned, or taken apart, so a
/// value that stands for something to do, like a file to close, can't be
/// forgotten (see docs/06a.1-linear-types.md).
///
/// The integers, `bool`, `char`, `str`, references, functions and slices
/// of `Discard` values have it, and boxes of them. A struct or enum has it
/// if it says so: with `#[derive(Discard)]`, dropping it drops each field;
/// with an impl, it says how itself, in its `discard`, as a list frees its
/// buffer (see docs/20-destructors.md).
///
/// ```
/// #[derive(Discard)]
/// struct Dropped { n: u8 }
///
/// // Not `Discard`: whoever has one must use it up.
/// struct Kept { n: u8 }
///
/// fn main() {
///     let _ = Dropped { n: 1 };
///     let Kept { n } = Kept { n: 2 };
///     assert_eq(&n, &2);
/// }
/// ```
#[intrinsic]
export trait Discard {
    /// Throws `self` away. Wherever a value is dropped, its type's
    /// `discard` is what's called: it's total, so it can be called on
    /// every path, the early ones of `?` too. Called by name, it drops
    /// `self` now, rather than at the end of its scope.
    fn discard(self);
}

/// What `impl Discard for { v: T | .. }` is an impl of: a type's values
/// that its refinement holds of may be thrown away, where the checker can
/// prove it holds, as an empty list of values that aren't `Discard` can.
/// Dropping one calls this `discard`, whose `self` the refinement holds
/// of. It's never a bound, and can't be named: a drop is the only call of
/// it (see docs/80-discard-when.md).
trait DiscardWhen {
    fn discard(self);
}

/// Says a type's values are copied, rather than moved: using one leaves
/// it where it was. It needs `Discard`, as a copy that can't be thrown
/// away would be one more value to use up.
///
/// The integers, `bool`, `char`, shared references and functions have it.
/// A struct or enum has it if it says so, with `#[derive(Copy)]`, and only
/// then.
#[intrinsic]
export trait Copy: Discard {}

/// Says a type is plain data: a value of it is its bytes, every pattern of
/// as many bytes as it takes is one of its values, and none of its bytes is
/// padding. So C may be lent memory of one, and read or write it as bytes
/// (docs/113-plain.md): an import may take a `&mut [T]` for any `T: Plain`.
///
/// The integers and the floats have it, and arrays of what has it. Nothing
/// else: not `bool`, which C could write a 2 in, nor `char`, nor references
/// or `Ptr`s, which C could make up, nor structs, enums or tuples, whose
/// layout T doesn't promise. It's sealed: no impl can add to it.
///
/// Code generic in a `T: Plain` may have C make a value of `T`, so a call
/// of it is given no refinement of `T` behind a `&mut` (docs/83-sources.md).
#[intrinsic]
export sealed trait Plain: Copy {}

/// How many bytes a value of `T` takes, as C lays it out: an array's are
/// its values', one after another.
#[intrinsic]
export fn size_of<T: Plain>() -> usize ends;

/// Exchanges the values `a` and `b` point to. Nothing is made, and nothing
/// thrown away, so it works for any type, `Discard` or not. What was
/// known of each is known of the other after.
///
/// ```
/// use core::mem::swap;
///
/// let (mut a, mut b) = ('a', 'b');
/// swap(&mut a, &mut b);
/// assert_eq(&(a, b), &('b', 'a'));
/// ```
#[intrinsic]
export fn swap<T>(a: &mut T, b: &mut T) ends ensures *a == old(*b), *b == old(*a);

/// Puts `src` where `dest` points and gives back what was there: how to
/// change what's behind a `&mut` whose type isn't `Discard`. What was known
/// of each is known of where it is after.
///
/// ```
/// use alloc::list::List;
/// use core::mem::replace;
///
/// // Takes a list out of what holds it, leaving an empty one.
/// fn drain(l: &mut List<u8>) -> List<u8> { replace(l, List::new()) }
///
/// fn main() {
///     let mut l = List::from_slice([1, 2].as_slice());
///     assert_eq(&drain(&mut l).len(), &2);
///     assert(l.is_empty());
/// }
/// ```
export fn replace<T>(dest: &mut T, src: T) -> { r: T | r == old(*dest) } ends ensures *dest == src {
    let mut s = src;
    swap(dest, &mut s);
    s
}
