// What `collect` makes of references holds them: it can't outlive what
// they point to. `C::Item = Self::Item` relates their lifetimes at the
// call, as it does their types.
// error: `a` doesn't live long enough
use alloc::list::List;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut keep: List<&u8> = List::new();
    {
        let a = [1u8, 2, 3];
        keep = a.iter().collect();
    }
    for x in &keep {
        out.line(x)?;
    }
    Ok(())
}
