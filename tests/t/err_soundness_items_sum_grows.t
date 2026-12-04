// A sum of two measures that grows bounds nothing: `up` may go up by two
// with each value and `most` down by one, so `up() + most()` may grow, and
// a value, less than `up()`, may pass what the sum was at the start (step
// 117).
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
        self.up() <= old(self.up()) + 2,
    {
        if self.left == 0 || self.up >= 100 {
            return None;
        }
        let v = self.up;
        self.up = self.up + 2;
        self.left = self.left - 1;
        Some(v)
    }
}

fn main() {
    let a: [u8; 5] = [0; 5];
    for v in Count::new(5) {
        let _ = a[v];
    }
}
// error: can't prove `i < self.len()` for argument `i` of `index`
