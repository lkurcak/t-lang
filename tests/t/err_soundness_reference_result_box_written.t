// What a call says of what the box it gives owns holds of the box as it
// was given: written since, the box holds another value, whatever was
// said of the one before (step 116).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn main() with alloc {
    let mut b = boxed(3);
    b.r = 4;
    let k: { k: usize | k == 3 } = b.rows();
    let _ = k;
}
// error: can't prove `k == 3`
