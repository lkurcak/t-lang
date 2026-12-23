// `wrap` is given `keep` and gives a closure that holds it, which gives it
// back: each of those closures' types has `keep`'s lifetime, and what the
// one inside needs of its own, that what it gives is what it holds, is
// asked where `wrap`'s body makes it (docs/06c-closures.md, L1 and L3).
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let same;
    {
        let s = Box::new(41u64);
        let keep = || *s + 1;
        let wrap = |k| move || k;
        let held = wrap(keep);
        same = held();
    }
    out.line(&same())?;
    Ok(())
}
// error: `s` doesn't live long enough
