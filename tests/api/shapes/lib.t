//! Shapes, and what they cover. `area` has the sums.
//!
//! # Units
//!
//! None: a `Side` is a number.
//!
//! ```rust
//! let s = shapes::Side::new(3); // `Side`, in code
//! assert_eq(&s.n, &3);
//! ```

export mod area;
mod corner;
pub mod inside;

export use self::corner::{Corner, corners as count};
export use self::area::Area;
export use core::cmp::Ordering;

/// The most sides anything here has. `Side` doesn't know it.
export const MOST: usize = 8;

/// How many shapes were made: a `static`, which `area::total` reads.
export static MADE: core::sync::Atomic<u64> = core::sync::Atomic::new(0);

/// A side, `n` long. `Side::new(3)` makes one, and `new` is in `Side`, not in
/// `Square`; `Sides<T>` has many, `Vec` is nothing here, and `n` is its own.
///
/// # Invariant
///
/// It's at least 1.
#[derive(Copy, Discard, Eq)]
export struct Side {
    /// How long it is.
    export n: u64,
    hidden: bool,
}

/// Sides, some of them. A `Side` each.
export type Sides<T> = (T, Side);

/// What's drawn. e.g. a square: it's one of `Kind::Dot`, .. `Kind::Square`.
/// A second sentence.
#[derive(Copy, Discard)]
export enum Kind {
    /// No size at all.
    Dot,
    /// Four of the same.
    Square(Side),
}

impl Side {
    /// One `n` long. Its `n` is the parameter; `twice` is a method.
    export fn new(n: { n: u64 | n > 0 }) -> Side { Side { n, hidden: false } }

    /// Twice it, as `Side::new` of twice `n` is.
    #[blame_caller]
    export fn twice(mut self) -> Side with panic {
        self.n = self.n + self.n;
        self
    }

    /// Not for others.
    #[allow(dead_code)]
    pub fn secret(&self) -> bool { self.hidden }
}

/// A box of `T`s.
#[derive(Discard where T: Discard)]
export struct Bag<T> { v: T }

/// What any bag has.
impl<T> Bag<T> {
    /// A bag of `v`.
    export fn new(v: T) -> Bag<T> { Bag { v } }
}

/// What a bag of what's `Copy` has too.
impl<T: Copy> Bag<T> {
    /// What's in it.
    export fn get(&self) -> T { self.v }
}

/// Of bytes.
impl Bag<u8> {
    /// A byte.
    export fn size(&self) -> usize { 1 }
}

/// Of pairs of bytes.
impl Bag<u16> {
    /// Two, and not what `size` of a `Bag<u8>` is.
    export fn size(&self) -> usize { 2 }
}

/// Bags in the order of what's in them.
impl<T: Eq> Eq for Bag<T> {
    fn eq(&self, other: &Bag<T>) -> bool { self.v == other.v }
}

/// Sides in a dependency's `Meters`: `units::Meters`, which has no page here.
export fn meters(s: Side) -> units::Meters { units::Meters { n: s.n } }

/// A dependency's trait, for a type of this one.
impl units::Count for Side {
    fn count(&self) -> u64 { self.n }
}

/// Only here.
#[derive(Discard)]
struct Private { x: u8 }

/// The longer of `a` and `b`.
///
/// Both are `Side`s, compared by `Ordering`, and `max` is this. `b` if they're
/// `Equal`, and not `Side`, `crate::area::total` or `core::cmp::max`.
export fn max(a: Side, b: Side) -> Side {
    if a.n > b.n { a } else { b }
}

export fn undocumented(_p: Side) with {} {
    let _ = Private { x: 1 };
}
