// A guess proved only from another that doesn't hold isn't kept: `j` goes
// up by at most one with each value if `i` does, but `i` goes up by two, so
// neither is bounded by what the iterator had, and `a[j]` may be past the
// end. The checker walks the body again with the guesses that held, until
// every one it assumes is proved (step 123). Of three values, `j` is 0, 2
// and then 4.
fn last(a: &[u8]) -> u8 with {} {
    let mut i: usize = 0;
    let mut j: usize = 0;
    let mut s: u8 = 0;
    for _x in a {
        j = i;
        if i < 1000 {
            i = i + 2;
        }
        s = a[j];
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&last(&[1, 2, 3]))?;
    Ok(())
}
// error: can't prove `i < self.len()` for argument `i` of `index`
