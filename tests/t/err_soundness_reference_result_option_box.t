// A box in an `Option` a call gives, changed through a `&mut` a pattern
// took of it: the `Option` is a new value, whatever was said of the box
// it held (step 116).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

fn some(n: usize) -> Option<{ b: Box<M> | b.rows() == n }> with alloc { Some(Box::new(M { r: n })) }

fn main() with alloc {
    let mut o = some(3);
    if let Some(b) = &mut o {
        b.r = 4;
    }
    if let Some(b) = o {
        let k: { k: usize | k == 3 } = b.rows();
        let _ = k;
    }
}
// error: can't prove `k == 3`
