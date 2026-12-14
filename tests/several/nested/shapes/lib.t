//! A library under another directory, which `t test` of the directory
//! above finds and tests alone.

/// The area of a rectangle, or nothing if it's too large.
export fn area(w: u64, h: u64) -> Option<u64> { core::num::checked_mul(w, h) }

#[test]
fn small() { assert_eq(&area(2, 3), &Some(6)); }
