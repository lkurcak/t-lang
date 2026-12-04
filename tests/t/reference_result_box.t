// What a call says of what a box it gives owns is known where it's
// called, as of what a shared reference points to: kept in a variable that
// may be written, in a struct's field, in an `Option` (step 116).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct S { b: Box<M> }

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn held(n: usize) -> { s: S | s.b.rows() == n } with alloc { S { b: Box::new(M { r: n }) } }

fn some(n: usize) -> Option<{ b: Box<M> | b.rows() == n }> with alloc { Some(Box::new(M { r: n })) }

fn of_mut_box(n: usize) -> { k: usize | k == n } with alloc {
    let mut b = boxed(n);
    let k = b.rows();
    b.r = k;
    k
}

fn of_held(n: usize) -> { k: usize | k == n } with alloc { held(n).b.rows() }

fn of_named_held(n: usize) -> { k: usize | k == n } with alloc {
    let s = held(n);
    s.b.rows()
}

fn of_some(n: usize) -> { k: usize | k == n } with alloc {
    match some(n) {
        Some(b) => b.rows(),
        None => n,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&of_mut_box(6))?;    // expect: 6
    out.line(&of_held(7))?;       // expect: 7
    out.line(&of_named_held(8))?; // expect: 8
    out.line(&of_some(9))?;       // expect: 9
    Ok(())
}
