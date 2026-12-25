//! Areas.

use crate::{Kind, Side};

/// What covers something.
export trait Area: Copy {
    /// What it's counted in.
    type Unit: Discard;

    /// What counting may do.
    effect e;

    /// How much, in its `Unit`s: `is_flat` asks it.
    fn area(self) -> Self::Unit with Self::e;

    /// Whether it covers nothing. It calls `area` once.
    fn is_flat(self) -> bool { false }
}

/// What `is_flat` knows.
export trait Flat: Area {
    /// Never.
    law fn is_flat(self) -> { r: bool | !r };
}

/// Closed to others.
export sealed trait Unit: Discard {
    /// Its name.
    fn name(&self) -> &'static str;

    /// Its name again.
    fn again(&self) -> &'static str { self.name() }
}

/// A side covers nothing, by itself.
impl Area for Side {
    type Unit = u64;
    effect e = {};

    /// Always 0, of a `Side`.
    fn area(self) -> u64 { 0 }
}

impl Area for Kind {
    type Unit = u64;
    effect e = {};

    fn area(self) -> u64 { 0 }
}

/// Of a type with no page here:
///
/// ```
/// use shapes::area::Area;
///
/// assert(!true.is_flat());
/// ```
///
/// ```text
/// not T
/// ```
impl Area for bool {
    type Unit = ();
    effect e = {};

    /// Nothing.
    fn area(self) { () }
}

/// Of anything's: a type parameter is no type of its own.
impl<'a, T: Area> Area for &'a T {
    type Unit = T::Unit;
    effect e = T::e;

    fn area(self) -> T::Unit with T::e { (*self).area() }
}

/// The areas of `sides`, added up.
export fn total(sides: &[Side]) -> u64 {
    let _ = sides;
    0
}

/// What's left of `total`, a number here and no function, without `part`.
export fn left(total: u64, part: { p: u64 | p <= total }) -> u64 { total - part }
