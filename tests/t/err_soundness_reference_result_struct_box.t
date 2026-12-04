// A box in a struct a call gives, written through the struct's field:
// what the call said of what it owned is of the value before (step 116).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct S { b: Box<M> }

fn make(n: usize) -> { s: S | s.b.rows() == n } with alloc { S { b: Box::new(M { r: n }) } }

fn main() with alloc {
    let mut s = make(3);
    s.b.r = 4;
    let k: { k: usize | k == 3 } = s.b.rows();
    let _ = k;
}
// error: can't prove `k == 3`
