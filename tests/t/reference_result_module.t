// A measure from another module is known by the value it's of, not by its
// body: what a call says of it, of what a reference it gives points to,
// is of that value, which a measure read later is of too. And a type that
// holds a reference to itself: what the reference a call gives points to
// is known, what a reference in that points to isn't, so making it ends
// (step 116).
mod m {
    #[derive(Discard)]
    pub struct M { r: usize }

    impl M {
        pub fn new(r: usize) -> { m: M | m.rows() == r } with {} { M { r } }

        #[measure]
        pub fn rows(&self) -> usize { self.r }
    }
}

use m::M;

#[derive(Discard)]
struct L { w: M }

impl L {
    fn weights(&self) -> { w: &M | w.rows() == self.w.rows() } with {} { &self.w }
}

#[derive(Discard)]
struct Node<'a> { v: u8, next: Option<&'a Node<'a>> }

impl<'a> Node<'a> {
    #[measure]
    fn value(&self) -> u8 { self.v }

    fn last(&self) -> { n: &Node | n.value() == self.value() } with {} { self }
}

fn rows(l: &L) -> { n: usize | n == l.w.rows() } with {} {
    let w = l.weights();
    w.rows()
}

fn value(n: &Node) -> { v: u8 | v == n.v } with {} { n.last().value() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l = L { w: M::new(6) };
    out.line(&rows(&l))?;           // expect: 6
    out.line(&l.weights().rows())?; // expect: 6
    let a = Node { v: 1, next: None };
    let b = Node { v: 2, next: Some(&a) };
    out.line(&value(&b))?; // expect: 2
    Ok(())
}
