// Counting down from one less than the length: the guess holds, `left -
// it.most()` never shrinks, but it starts at -1, so at the last value
// `left` may be 0 already (step 123).
fn left(a: &[u8]) -> usize with {} {
    if a.len() == 0 {
        return 0;
    }
    let mut left = a.len() - 1;
    for _x in a {
        left -= 1;
    }
    left
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&left(&[1, 2, 3]))?;
    Ok(())
}
// error: `-=` may panic, but `left` doesn't say `with panic`
