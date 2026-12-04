// What a call's result says of what a shared reference or a box it gives
// points to is known where it's called: the reference points to one
// value, which can't change while it lives, so a measure of it read later
// is the one the result's refinement was about (step 116).
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct L { w: M, n: usize }

impl L {
    #[measure]
    fn inputs(&self) -> usize { self.w.r }

    fn weights(&self) -> { w: &M | w.rows() == self.inputs() } with {} { &self.w }

    fn three(&self) -> { w: &M | w.rows() == 3 } with panic {
        if self.w.r != 3 {
            panic("not three");
        }
        &self.w
    }

    fn count(&self) -> { c: &usize | *c == self.n } with {} { &self.n }

    fn first(&self) -> Option<{ w: &M | w.rows() == self.inputs() }> with {} { Some(&self.w) }
}

#[derive(Discard)]
struct Pair<'a> { a: &'a M, b: &'a M }

fn free(l: &L) -> { w: &M | w.rows() == l.inputs() } with {} { &l.w }

fn pair(l: &L) -> { p: Pair | p.a.rows() == l.inputs() && p.b.rows() == l.inputs() } with {} {
    Pair { a: &l.w, b: &l.w }
}

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn same(l: &L) -> { n: usize | n == l.inputs() } with {} { free(l).rows() }

fn named(l: &L) -> { n: usize | n == l.inputs() } with {} {
    let w = l.weights();
    w.rows()
}

fn field(l: &L) -> { n: usize | n == l.inputs() } with {} { l.weights().r }

fn three(l: &L) -> { n: usize | n == 3 } with panic { l.three().rows() }

fn count(l: &L) -> { n: usize | n == l.n } with {} { *l.count() }

fn first(l: &L) -> { n: usize | n == l.inputs() } with panic { l.first().unwrap().rows() }

fn matched(l: &L) -> { n: usize | n == l.inputs() } with {} {
    match l.first() {
        Some(w) => w.rows(),
        None => l.inputs(),
    }
}

fn both(l: &L) -> { n: usize | n == l.inputs() } with {} {
    let p = pair(l);
    p.a.rows() - p.b.rows() + p.a.rows()
}

fn of_box(n: usize) -> { k: usize | k == n } with alloc { boxed(n).rows() }

fn of_named_box(n: usize) -> { k: usize | k == n } with alloc {
    let b = boxed(n);
    b.rows()
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let l = L { w: M { r: 3 }, n: 7 };
    out.line(&same(&l))?;        // expect: 3
    out.line(&named(&l))?;       // expect: 3
    out.line(&field(&l))?;       // expect: 3
    out.line(&three(&l))?;       // expect: 3
    out.line(&count(&l))?;       // expect: 7
    out.line(&first(&l))?;       // expect: 3
    out.line(&matched(&l))?;     // expect: 3
    out.line(&both(&l))?;        // expect: 3
    out.line(&of_box(4))?;       // expect: 4
    out.line(&of_named_box(5))?; // expect: 5
    Ok(())
}
