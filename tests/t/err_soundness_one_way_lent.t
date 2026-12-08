// A field lent `&mut` to a call that says nothing of it may be anything
// after: that it only goes up isn't proved. `clear` sets it to 0, and
// `1000 / t.n` divides by 0 the second time round.
#[derive(Discard)]
struct Tally {
    n: u64,
}

fn clear(t: &mut Tally) with {} {
    t.n = 0;
}

fn per(t: &mut Tally, k: u32) -> u64 with {} {
    if t.n == 0 {
        return 0;
    }
    let mut i: u32 = 0;
    let mut q: u64 = 0;
    while i < k {
        q = 1000 / t.n;
        clear(t);
        i = i + 1;
    }
    q
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut t = Tally { n: 5 };
    out.line(&per(&mut t, 3))?;
    Ok(())
}
// error: `/` may panic, but `per` doesn't say `with panic`
