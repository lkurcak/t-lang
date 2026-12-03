// An integer is `Plain`, so the two impls are for one type.
use core::mem::Plain;

trait Width {}

impl<T: Plain> Width for T {}

impl Width for u8 {}
// error: overlaps `impl Width for T`

fn main() {}
