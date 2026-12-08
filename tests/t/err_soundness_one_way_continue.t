// A guess must hold at each `continue` as at the end of the body: here
// `r` goes down only on the way to one. From 1, it's 0 the second time
// round, and `10 / r` divides by 0.
fn skip(a: &[u8]) -> u32 with {} {
    let mut r: u32 = 1;
    let mut q: u32 = 0;
    let mut i: usize = 0;
    while i < a.len() {
        q = 10 / r;
        i = i + 1;
        if a[i - 1] < 5 && r > 0 {
            r = r - 1;
            continue;
        }
        if r < 100 {
            r = r + 1;
        }
    }
    q
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&skip(&[1, 2, 3]))?;
    Ok(())
}
// error: `/` may panic, but `skip` doesn't say `with panic`
