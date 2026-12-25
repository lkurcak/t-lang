//! Boxes: values on the heap.

use core::fmt::{Debug, Display, Write};

/// A value on the heap, which the box owns: `Box::new(x)` moves `x` there,
/// and `*b` is what box `b` holds, which can be read, changed, or moved
/// out, using the box up. It's how a type can hold itself, as a list's
/// node holds the rest of the list.
///
/// `Box::new` allocates, so it says `with alloc`, and aborts if there's no
/// memory left (see docs/16-out-of-memory.md). A box is `Discard` if what
/// it holds is, and `Eq` if that is, comparing what they hold. It's never
/// `Copy`: a copy would be a second owner.
///
/// ```
/// use alloc::boxed::Box;
///
/// enum Sum { Leaf(u32), Add(Box<Sum>, Box<Sum>) }
///
/// fn total(s: Sum) -> u32 {
///     match s {
///         Sum::Leaf(n) => n,
///         Sum::Add(a, b) => checked_add(total(*a), total(*b)).unwrap(),
///     }
/// }
///
/// fn main() {
///     let two = Box::new(Sum::Leaf(2));
///     assert_eq(&total(Sum::Add(two, Box::new(Sum::Leaf(3)))), &5);
/// }
/// ```
#[intrinsic]
export struct Box<T> {}

/// What it holds.
impl<T: Display> Display for Box<T> {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        Display::fmt(&**self, w)
    }
}

/// What it holds.
impl<T: Debug> Debug for Box<T> {
    #[blame_caller]
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e { Debug::fmt(&**self, w) }
}
