// Two loops over 200 values each count to 400: the second's guess is of
// what `n` was as it started, at most 200, plus 200, which doesn't fit a
// `u8` (step 123).
fn twice_over(a: &[u8; 200]) -> u8 with {} {
    let mut n: u8 = 0;
    for _x in a {
        n += 1;
    }
    for _x in a {
        n += 1;
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&twice_over(&[1; 200]))?;
    Ok(())
}
// error: `+=` may panic, but `twice_over` doesn't say `with panic`
