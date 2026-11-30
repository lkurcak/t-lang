// A generic measure at a type argument the result writes: `v` of a
// `Wrap<u8>` reads its `u8`, as `T: Int` lets it.
use alloc::list::List;
use core::num::Int;

#[derive(Copy, Discard)]
struct Wrap<T> { v: T }

impl<T: Int> Wrap<T> {
    #[measure]
    fn v(&self) -> T { self.v }
}

#[derive(Discard)]
struct Image { w: Wrap<u8>, px: List<u8> }

impl Image {
    fn bytes(&mut self) -> &mut [u8] ensures self.w.v() == old(self.w.v()) {
        self.px.as_mut_slice()
    }
}

fn main() {}
// error: `ensures` can't name `self.w.v()` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `self.w.v()` reads a `u8`; write `old(..)`
