// A variant used as a function is a closure where it's written, so one that
// a closure gives and nothing else, `|| E::V`, is written just where that
// one's body is. The two were taken for one, "this closure's type would have
// itself in it", or stopped `t check`, to 0.154.1; and so did a `match` on one.
#[derive(Discard)]
enum E { V(u8), W(u8, u8) }

fn sum(e: E) -> u8 {
    match e { E::V(x) => x, E::W(a, b) => a / 2 + b / 2 }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let f = || E::V;
    out.line(&sum(f()(1)))?; // expect: 1
    let g = || || E::W;
    out.line(&sum(g()()(4, 8)))?; // expect: 6
    let both = |n: u8| (E::V, Some, n);
    let (v, some, n) = both(3);
    out.line(&sum(v(n)))?; // expect: 3
    let n: Option<u8> = some(n);
    out.line(&(n == Some(3)))?; // expect: true
    let ok = || Ok;
    let r: Result<u8, bool> = ok()(5);
    out.line(&(r == Ok(5)))?; // expect: true
    let n = 12u8;
    let lend = |k: &u8| { let _k = k; Some };
    let m: Option<&u8> = lend(&n)(&n);
    let each = || Some;
    let k: Option<&u8> = each()(&n);
    out.line(&(m == k))?; // expect: true

    let h = |a: u8| match E::V { v => v(a) };
    out.line(&sum(h(6)))?; // expect: 6
    let e = match (E::W, 10u8) { (w, a) => w(a, a) };
    out.line(&sum(e))?; // expect: 10
    let r = &E::V;
    out.line(&sum(r(11)))?; // expect: 11
    Ok(())
}
