// A value that goes up on one path and down on another goes neither way
// only: from 1, down to 0 the first time round, and `10 / r` divides by
// 0 the second.
fn wander(a: &[u8]) -> u32 with {} {
    let mut r: u32 = 1;
    let mut q: u32 = 0;
    let mut i: usize = 0;
    while i < a.len() {
        q = 10 / r;
        if a[i] > 5 {
            if r < 100 {
                r = r + 1;
            }
        } else if r > 0 {
            r = r - 1;
        }
        i = i + 1;
    }
    q
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&wander(&[1, 2, 3]))?;
    Ok(())
}
// error: `/` may panic, but `wander` doesn't say `with panic`
