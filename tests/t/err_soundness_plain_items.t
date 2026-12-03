// A closure given what an iterator gives is walked knowing what that is,
// unless the callee has another way to an item: a `Plain` one, C.
use core::mem::{Plain, size_of};

extern fn set<T: Plain>(dst: &mut T, b: u8, n: usize);

fn need8(_r: { r: usize | r < 8 }) {}

fn each<X: Iterator + Discard, F: FnMut(X::Item) + Discard>(it: X, f: F) where X::Item: Plain {
    let mut it = it;
    let mut f = f;
    if let Some(x) = it.next() {
        let mut y = x;
        // SAFETY: `set` writes the `n` bytes of the item it's lent.
        unsafe { set(&mut y, 0xff, size_of::<X::Item>()) };
        f(y);
    }
}

fn main() {
    each(0..8, |x: usize| need8(x));
    // error: can't prove `r < 8` for argument `_r` of `need8`
}
