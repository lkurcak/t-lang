// Where branches meet, a shared reference each borrowed of a place points
// to what that place held on its branch, which can't change while the
// reference lives: so what was known of it there is known after, of
// whichever branch was taken (step 116).
#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

#[derive(Discard)]
struct L { w: M }

impl L {
    #[measure]
    fn inputs(&self) -> usize { self.w.r }

    fn first(&self) -> Option<{ w: &M | w.rows() == self.inputs() }> with {} { Some(&self.w) }
}

fn either(c: bool, a: &M, b: &M) -> { r: usize | r == 3 } with {} {
    if a.r != 3 || b.r != 3 {
        return 3;
    }
    let w = if c { a } else { b };
    w.r
}

fn field(c: bool, a: &M, b: &M) -> { r: usize | r == 3 } with {} {
    if a.r != 3 || b.r != 3 {
        return 3;
    }
    *if c { &a.r } else { &b.r }
}

fn pick(l: &L) -> { w: &M | w.rows() == l.inputs() } with {} {
    match l.first() {
        Some(w) => w,
        None => &l.w,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let (a, b) = (M { r: 3 }, M { r: 3 });
    out.line(&either(true, &a, &b))?; // expect: 3
    out.line(&field(false, &a, &b))?; // expect: 3
    let l = L { w: M { r: 5 } };
    out.line(&pick(&l).rows())?; // expect: 5
    Ok(())
}
