// What `give` gives is the `keep` it holds, which borrows `s`: its
// result's type has `keep`'s lifetime, worked out as any left out in a
// closure's result is (docs/06c-closures.md, L1). It had none, and `got`
// outlived `s`.
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let got;
    {
        let s = Box::new(41u64);
        let keep = || *s + 1;
        let give = move || keep;
        got = give();
    }
    out.line(&got())?;
    Ok(())
}
// error: `s` doesn't live long enough
