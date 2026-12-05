// A guess must hold at a `continue` too, not only at the end of the body:
// here each `+=` fits where it is, but along the `continue` `n` goes up by
// two, so `n + it.most()` may grow, and the guess isn't kept (step 123).
// After 50 values `n` is 100, and the other 205 take it past 255.
fn count(a: &[u8; 255]) -> u8 with {} {
    let mut n: u8 = 0;
    for _x in a {
        if n < 100 {
            n += 2;
            continue;
        }
        n += 1;
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&count(&[1; 255]))?;
    Ok(())
}
// error: `+=` may panic, but `count` doesn't say `with panic`
