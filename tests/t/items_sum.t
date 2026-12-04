// What an iterator of the program's own gives is bounded by a sum of two of
// its measures, where neither alone is: `up` goes up by at most one with
// each value, and `most` down by at least one, so `up() + most()` never
// grows, and each value, less than `up()`, is less than what the sum was at
// the start (step 117, docs/117-what-enumerate-counts.md).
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

fn last(a: &[u8; 5]) -> u8 with {} {
    let mut n = 0;
    for v in Count::new(5) {
        n = a[v];
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&last(&[1, 2, 3, 4, 5]))?; // expect: 5
    Ok(())
}
