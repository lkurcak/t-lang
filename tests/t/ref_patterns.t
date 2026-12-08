// `&p` and `&mut p` (docs/129-guards.md): a reference in the value's type,
// matched by what it points to, which what `p` binds is copied out of.
#[derive(Copy, Discard)]
struct Point { x: u8, y: u8 }

#[derive(Copy, Discard)]
enum Loc { Resolved(Point), Pending }

// t-aoc26's seventh day: what `Map::get` gives.
fn first(o: Option<&Loc>) -> u8 {
    match o {
        Some(&Loc::Resolved(p)) => p.x + p.y,
        Some(&Loc::Pending) => 1,
        None => 0,
    }
}

fn sum(v: &[(u8, u8)]) -> u8 {
    let mut n = 0u8;
    for &(x, y) in v.iter() {
        n = n + x + y;
    }
    let f = |&(x, _): &(u8, u8)| x;
    n + f(&(1, 2))
}

fn through_mut(r: &mut u8) -> u8 {
    let &mut x = r;
    x
}

fn two(r: &&u8) -> u8 {
    let &&x = r;
    let &(mut y) = *r;
    y = y + x;
    y
}

// Under a reference the pattern looks through, a field that's one.
fn under(o: &(&u8, u8)) -> u8 {
    match o {
        (&x, y) => x + *y,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l = Loc::Resolved(Point { x: 1, y: 2 });
    out.line(&first(Some(&l)))?;            // expect: 3
    out.line(&first(Some(&Loc::Pending)))?; // expect: 1
    out.line(&first(None))?;                // expect: 0
    out.line(&sum(&[(1, 2), (3, 4)]))?;     // expect: 11
    let mut n = 7u8;
    out.line(&through_mut(&mut n))?; // expect: 7
    out.line(&two(&&4))?;            // expect: 8
    out.line(&under(&(&2, 3)))?;     // expect: 5
    Ok(())
}
