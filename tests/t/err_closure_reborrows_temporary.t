// `&mut n` where a `&` is wanted, in a closure, still borrows `n` by
// `&mut`: `n` must be `mut` (retrospective 27).
fn take(x: &i64) -> i64 { *x }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let n: i64 = 2;
    let mut f = || take(&mut n);
    out.line(&f())?;
    Ok(())
}
// error: this closure changes `n`, so it borrows it mutably, and `n` isn't declared `mut`
