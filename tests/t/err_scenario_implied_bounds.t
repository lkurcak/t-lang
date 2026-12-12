// What a function may do where bounds hold is said with the bounds that
// matter: an adapter's of an adapter is `BoundedIterator` where its
// iterator is, so only the iterator's bound is said, where every one on
// the way was.
use core::iter::Enumerate;

fn third<I: Iterator<Item = u8>>(it: &mut Enumerate<Enumerate<Enumerate<I>>>, n: u8) -> u8
with <Enumerate<Enumerate<Enumerate<I>>> as Iterator>::e {
    let _ = it.next();
    n + 1
}

fn main() {}
// error: `+` may panic where `I: BoundedIterator`, but `third` says
