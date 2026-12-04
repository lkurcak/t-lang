// What a call's reference points to, and what a reference in that points
// to: each one value, made when it's read, through a temporary or a
// variable alike (step 116). A type that holds a reference to itself ends
// where the reading does (lemma R3 of docs/116-reference-results.md).
#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct Pair<'a> { a: &'a M }

#[derive(Discard)]
struct Net<'a> { p: Pair<'a>, w: usize }

impl<'a> Net<'a> {
    #[measure]
    fn width(&self) -> usize { self.w }

    fn pair(&self) -> { p: &Pair<'a> | p.a.rows() == self.width() } with panic {
        if self.p.a.r != self.w {
            panic("a net's pair is as wide as it");
        }
        &self.p
    }
}

fn deep(n: &Net) -> { k: usize | k == n.width() } with panic { n.pair().a.rows() }

fn named(n: &Net) -> { k: usize | k == n.width() } with panic {
    let p = n.pair();
    let a = p.a;
    a.rows()
}

#[derive(Discard)]
struct Node<'a> { v: usize, next: Option<&'a Node<'a>> }

fn last<'a>(n: &'a Node<'a>) -> &'a Node<'a> with {} { n }

fn third(n: &Node) -> usize with {} {
    let m = last(n);
    match m.next {
        Some(k) => match k.next {
            Some(j) => j.v,
            None => k.v,
        },
        None => m.v,
    }
}

// A struct that holds a reference to itself, of which there's no value, so
// the arm that has one can't be reached: but it's checked, and putting what
// a reference to it points to in a variable's place stops at the type it's
// in already (R3).
#[derive(Discard)]
struct Ring<'a> { v: usize, next: &'a Ring<'a> }

fn ring(r: Option<&Ring>) -> usize with {} {
    match r {
        Some(x) => {
            let n = x.next;
            n.next.v
        },
        None => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    let m = M { r: 4 };
    let n = Net { p: Pair { a: &m }, w: 4 };
    out.line(&deep(&n))?;  // expect: 4
    out.line(&named(&n))?; // expect: 4
    let c = Node { v: 7, next: None };
    let b = Node { v: 6, next: Some(&c) };
    let a = Node { v: 5, next: Some(&b) };
    out.line(&third(&a))?;  // expect: 7
    out.line(&ring(None))?; // expect: 0
    Ok(())
}
// warning: struct `Ring` has no values
// warning: unreachable pattern
