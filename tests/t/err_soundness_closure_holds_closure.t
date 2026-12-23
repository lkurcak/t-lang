// `outer` holds `keep`, which borrows `s`, so it can't outlive `s`: its
// type has `keep`'s lifetime among its own (docs/06c-closures.md, L1).
// From 0.8.0 to 0.145.0 the `keep` in it had none, and this read a box
// that was freed.
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let outer;
    {
        let s = Box::new(41u64);
        let keep = || *s + 1;
        outer = move || keep();
    }
    out.line(&outer())?;
    Ok(())
}
// error: `s` doesn't live long enough
