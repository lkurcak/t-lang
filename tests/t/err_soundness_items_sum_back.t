// A sum `next` keeps but `next_back` grows bounds nothing: either may be
// called, as `rev` does, so what a value has must hold of both (lemma I2 of
// docs/82-item-invariants.md; step 117).
use core::iter::DoubleEndedIterator;

#[derive(Discard)]
struct Count { up: usize, left: usize }

impl Count {
    fn new(n: usize) -> { c: Count | c.up() == 0 && c.most() == n } { Count { up: 0, left: n } }

    #[measure]
    fn up(&self) -> usize { self.up }
}

impl BoundedIterator for Count {
    #[measure]
    fn most(&self) -> usize { self.left }
}

impl Iterator for Count {
    type Item = usize;
    effect e = {};

    fn next(
        &mut self,
    ) -> { r: Option<{ v: usize | v < self.up() }> | r.is_some() || self.up() == old(self.up()) }
    ensures
        self.up() <= old(self.up()) + 1,
    {
        if self.left == 0 || self.up >= 100 {
            return None;
        }
        let v = self.up;
        self.up = self.up + 1;
        self.left = self.left - 1;
        Some(v)
    }
}

impl DoubleEndedIterator for Count {
    fn next_back(
        &mut self,
    ) -> { r: Option<{ v: usize | v < self.up() }> | r.is_some() || self.up() == old(self.up()) }
    ensures
        self.up() <= old(self.up()) + 2,
    {
        if self.left == 0 || self.up >= 100 {
            return None;
        }
        let v = self.up;
        self.up = self.up + 2;
        self.left = self.left - 1;
        Some(v + 1)
    }
}

fn main() {
    let a: [u8; 5] = [0; 5];
    for v in Count::new(5).rev() {
        let _ = a[v];
    }
}
// error: can't prove `i < self.len()` for argument `i` of `index`
