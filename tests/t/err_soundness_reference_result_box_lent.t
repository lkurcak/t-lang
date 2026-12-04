// A box a call gives, lent `&mut` to a function that changes what it
// owns: what the first call said of it is of the value before (step 116).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }

    fn set(&mut self, r: usize) with {} {
        self.r = r;
    }
}

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn bump(b: &mut Box<M>) with {} {
    b.r = 4;
}

fn main() with alloc {
    let mut b = boxed(3);
    bump(&mut b);
    let k: { k: usize | k == 3 } = b.rows();
    let _ = k;
    let mut c = boxed(3);
    c.set(4);
    let k: { k: usize | k == 3 } = c.rows();
    let _ = k;
}
// error: can't prove `k == 3`
// error: can't prove `k == 3`
