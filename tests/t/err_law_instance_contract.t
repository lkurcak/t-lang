// An impl of `BoundedIterator` for one type of a generic iterator is
// checked against what `next` says, not its body: this body keeps the law,
// but its signature doesn't say how `left` moves, so the law isn't proved
// (docs/124-ranges-bounded.md).
#[derive(Discard where T: Discard)]
struct Repeat<T> { left: usize, v: T }

impl<T: Copy> Iterator for Repeat<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> {
        if self.left == 0 {
            return None;
        }
        self.left = self.left - 1;
        Some(self.v)
    }
}

impl BoundedIterator for Repeat<u8> {
    #[measure]
    fn most(&self) -> usize { self.left }
}

fn main() {}
// error: can't prove `!r.is_some() || self.most() < old(self.most())` for the result of `next`
// error: can't prove `self.most() <= old(self.most())` for what `next` ensures
