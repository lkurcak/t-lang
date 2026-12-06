// A closure that gives a `&mut` where a `&` is wanted, of what isn't a
// place: `&mut n` itself, or what a call gives. It's made as it is, then
// reborrowed, so the closure uses `n` as making it does, by `&mut`. Working
// out what such a closure captures never ended, and `t check` overflowed
// its stack (retrospective 27).
fn take(x: &i64) -> i64 { *x }

fn pick(x: &mut i64) -> &mut i64 {
    *x = *x + 1;
    x
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut n: i64 = 2;
    let mut f = || take(&mut n);
    out.line(&f())?; // expect: 2
    let mut g = || take(pick(&mut n));
    out.line(&g())?; // expect: 3
    let mut h = || {
        let r: &i64 = &mut n;
        *r + 10
    };
    out.line(&h())?; // expect: 13
    // In a closure in a closure.
    let mut k = || {
        let inner = || take(&mut (n + 1));
        inner() + take(&mut n)
    };
    out.line(&k())?; // expect: 7
    Ok(())
}
