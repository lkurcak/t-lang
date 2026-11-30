// A field of a type parameter with a bound that can give a `&mut u8` into
// it: at `T = u8`, `get` gives the field itself, so the result may point
// at it, whatever this body does.
use core::num::Int;

trait Byte {
    fn byte(&mut self) -> &mut u8;
}

impl Byte for u8 {
    fn byte(&mut self) -> &mut u8 { self }
}

struct S<T: Int + Byte> { t: T, c: u8 }

impl<T: Int + Byte> S<T> {
    fn c(&mut self) -> &mut u8 ensures self.t == old(self.t) { &mut self.c }
}

fn main() {}
// error: `ensures` can't name `self.t` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `self.t` is a `T`, which may be one of them; write `old(..)`
