// A guess proved only from another that doesn't hold isn't kept: `j` only
// goes up if `i` does, as it's what `i` was, but `i` goes down. The first
// walk with guesses finds `i`'s doesn't hold, and the second `j`'s. From
// 1, `i` is 0 the second time round, and `j` with it the third.
fn f(n: u32, k: u32) -> u32 with {} {
    let mut i: u32 = 1;
    let mut j: u32 = 1;
    let mut q: u32 = 0;
    let mut t: u32 = 0;
    while t < k {
        q = n / j;
        j = i;
        if i > 0 {
            i = i - 1;
        }
        t = t + 1;
    }
    q
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f(100, 4))?;
    Ok(())
}
// error: `/` may panic, but `f` doesn't say `with panic`
