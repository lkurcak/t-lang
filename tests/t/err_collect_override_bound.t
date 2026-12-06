// An impl's `collect` says its bound as the trait's says it at its type:
// `C::Item` is `Self::Item`, which is `u8` here.
// error: its bound says `C: FromIterator<Item = u16>`, where the trait's says `C: FromIterator<Item = u8>`
use core::iter::FromIterator;

#[derive(Discard)]
struct Count { n: u8 }

impl Iterator for Count {
    type Item = u8;
    effect e = {};

    fn next(&mut self) -> Option<u8> { None }

    fn collect<C: FromIterator<Item = u16>>(self) -> C with {Self::e, C::e} where Self: Discard {
        C::empty()
    }
}

fn main() {}
