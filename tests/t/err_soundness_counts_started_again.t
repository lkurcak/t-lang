// The `for`'s iterator given a new one that starts again: what it has left
// grows, so `n + it.most()` does, and the guess fails where it's given
// (step 123). `n` would count 100, then 200 more.
fn again(a: &[u8; 200]) -> u8 with {} {
    let mut n: u8 = 0;
    let mut once = true;
    for _x in it: a {
        n += 1;
        if once && n == 100 {
            it = a.iter();
            once = false;
        }
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&again(&[1; 200]))?;
    Ok(())
}
// error: `+=` may panic, but `again` doesn't say `with panic`
