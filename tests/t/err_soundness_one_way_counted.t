// A variable a `for` counts with is guessed of one way only where it went
// that way each time round, and the guess is proved as any other: here `v`
// goes up while `j` is what it started as, and down after, so it goes
// neither way only. Of four values, `v - 10` underflows the fourth time
// round: `v` is 10, 11, 10, then 9.
fn f(a: &[u8]) -> u8 with {} {
    let mut v: u8 = 10;
    let mut j: u8 = 10;
    let mut s: u8 = 0;
    for _x in a {
        s = v - 10;
        if j >= 10 {
            if v < 200 {
                v = v + 1;
            }
        } else if v > 0 {
            v = v - 1;
        }
        if j > 0 {
            j = j - 1;
        }
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f(&[1, 2, 3, 4]))?;
    Ok(())
}
// error: `-` may panic, but `f` doesn't say `with panic`
