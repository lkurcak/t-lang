// A count that may go up by two with each value isn't bounded by what the
// iterator had: `n + it.most()` may grow, so the invariant the checker
// guesses, that it's at most what it was as the loop started, isn't proved
// at the end of the body, and isn't assumed (step 123). At 128 values `n`
// would pass 255.
fn twice(a: &[u8; 200]) -> u8 with {} {
    let mut n: u8 = 0;
    for x in a {
        n += 1;
        if *x > 0 {
            n += 1;
        }
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&twice(&[1; 200]))?;
    Ok(())
}
// error: `+=` may panic, but `twice` doesn't say `with panic`
