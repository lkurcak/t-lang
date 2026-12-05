// An impl of a law's trait for fewer types than its supertrait's impl is
// proved from what the method says at those types, not from its body
// (docs/124-ranges-bounded.md). `next` says nothing, and `most` is always
// 1, so the laws don't hold: refused. Were the law assumed at the call of
// `next` it's proved from, it would prove itself.
#[derive(Discard where T: Discard)]
struct Once<T> { v: Option<T> }

impl<T> Iterator for Once<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> {
        let mut v = None;
        core::mem::swap(&mut v, &mut self.v);
        v
    }
}

impl BoundedIterator for Once<u8> {
    #[measure]
    fn most(&self) -> usize { 1 }
}

impl ExactSizeIterator for Once<u8> {}

fn main() {}
// error: can't prove `!r.is_some() || self.most() < old(self.most())` for the result of `next`
// error: can't prove `r.is_some() == (old(self.len()) > 0)` for the result of `next`
// error: can't prove `self.len() + 1 == old(self.len()) || (self.len() == 0 && old(self.len()) == 0)` for what `next` ensures
