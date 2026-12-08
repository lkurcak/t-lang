// A value that only goes up, but on one path is set back below where it
// started: neither guess holds there. With `r` from 1, `n / r` divides by
// 0 the second time round.
fn halve(n: u32, k: u32) -> u32 with {} {
    let mut r: u32 = 1;
    let mut i: u32 = 0;
    let mut q: u32 = 0;
    while i < k {
        q = n / r;
        if i == 0 {
            r = 0;
        } else if r < 1000 {
            r = r * 2;
        }
        i = i + 1;
    }
    q
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&halve(100, 3))?;
    Ok(())
}
// error: `/` may panic, but `halve` doesn't say `with panic`
