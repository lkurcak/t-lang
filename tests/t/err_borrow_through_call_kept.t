#[derive(Discard)]
struct P { a: u8, b: u8 }

fn get(p: &mut P) -> &mut P { p }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut p = P { a: 1, b: 2 };
    // `r` is `p.a`, so `p` is borrowed while `r` is around.
    let r = &mut get(&mut p).a;
    let q = p;
    *r = 7;
    out.line(&q.a)?;
    Ok(())
}
// error: cannot move out of `p` while `p` is mutably borrowed
