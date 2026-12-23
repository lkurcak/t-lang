// `get`'s result borrows `n` for as long as `get` does: what its body needs
// of its two lifetimes, its borrow's and its result's. It's written in
// `x`, which has two of its own, and each closure's were named alike, `'_k0`
// and `'_k1`: the borrow checker, which goes by the names, asked it of
// `x`'s, and `r` outlived `n` (docs/06c-closures.md, L3). From 0.8.0 to
// 0.145.0 this read a box that was freed.
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let (a, b) = (1u8, 2u8);
    let x = || {
        let _ = (a, b);
        let r;
        {
            let n = Box::new(5i64);
            let get = |_y: &u8| &*n;
            r = get(&0);
        }
        *r
    };
    out.line(&x())?;
    Ok(())
}
// error: `n` doesn't live long enough
