// A reference one branch got from a call that says what it points to, and
// the other from one that doesn't, or borrowed of a place nothing's known
// of: after the branches meet, neither's is known, nor after a branch that
// may have replaced it (step 116).
#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

fn three(m: &M) -> { w: &M | w.rows() == 3 } with panic {
    if m.r != 3 {
        panic("not three");
    }
    m
}

fn any(m: &M) -> &M with {} { m }

fn pick(a: &M, b: &M, c: bool) with panic {
    let w = if c { three(a) } else { any(b) };
    let k: { k: usize | k == 3 } = w.rows();
    let _ = k;
    let mut v = three(a);
    if c {
        v = any(b);
    }
    let k: { k: usize | k == 3 } = v.rows();
    let _ = k;
    let u = if c { three(a) } else { b };
    let k: { k: usize | k == 3 } = u.rows();
    let _ = k;
}

fn lent(a: &mut M, b: &M, c: bool) with {} {
    a.r = 3;
    let w = if c { &*a } else { b };
    let k: { k: usize | k == 3 } = w.r;
    let _ = k;
}

fn main() with panic {
    let (a, b) = (M { r: 3 }, M { r: 4 });
    pick(&a, &b, a.r == 4);
    pick(&a, &b, a.r == 3);
    let mut d = M { r: 1 };
    lent(&mut d, &b, false);
}
// error: can't prove `k == 3`
// error: can't prove `k == 3`
// error: can't prove `k == 3`
// error: can't prove `k == 3`
