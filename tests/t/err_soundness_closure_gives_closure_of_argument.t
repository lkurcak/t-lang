// The closure `reader` gives holds its argument, so it borrows for as long
// as that does: the lifetime in its result's type is its parameter's, which
// each call picks (docs/06c-closures.md, L1). Its result's type had none,
// and `read` outlived `s`.
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let reader = |x: &Box<u64>| move || **x;
    let read;
    {
        let s = Box::new(41u64);
        read = reader(&s);
    }
    out.line(&read())?;
    Ok(())
}
// error: `s` doesn't live long enough
