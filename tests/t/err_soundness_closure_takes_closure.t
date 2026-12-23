// `id` is given `keep` and gives it back: its parameter's type and its
// result's have `keep`'s lifetime, the same one (docs/06c-closures.md,
// L1). They had none, and `same` outlived `s`.
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let same;
    {
        let s = Box::new(41u64);
        let keep = || *s + 1;
        let id = |k| k;
        same = id(keep);
    }
    out.line(&same())?;
    Ok(())
}
// error: `s` doesn't live long enough
