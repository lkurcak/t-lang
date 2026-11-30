// What a box owns is in the value: the `u8` behind `self.b` is one the
// result may point to.
use alloc::boxed::Box;

#[derive(Discard)]
struct Holder { b: Box<u8>, c: u8 }

impl Holder {
    fn c(&mut self) -> &mut u8 ensures *self.b == old(*self.b) { &mut self.c }
}

fn main() {}
// error: `ensures` can't name `*self.b` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `*self.b` is a `u8`; write `old(..)`
