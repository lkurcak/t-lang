// The closure `make` returns holds `keep`, which borrows `s`, a variable of
// `make`'s: what it stands for has `keep`'s lifetime, which isn't one an
// `impl Fn` of `make`'s may have (docs/06c-closures.md, L1). It had none,
// and `main` called a closure whose box was freed.
use alloc::boxed::Box;

fn make() -> impl Fn() -> u64 + Discard {
    let s = Box::new(41u64);
    let keep = || *s + 1;
    move || keep()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let made = make();
    out.line(&made())?;
    Ok(())
}
// error: `s` doesn't live long enough
