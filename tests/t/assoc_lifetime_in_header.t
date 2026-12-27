// An impl for a tuple or an array with a lifetime in it, which its associated
// type has: what it is there is found through both.
trait Keep { type Out; fn keep(self) -> Self::Out with {}; }

impl<'a> Keep for (&'a i64, u8) {
    type Out = &'a i64;
    fn keep(self) -> &'a i64 with {} { self.0 }
}

impl<'a> Keep for [&'a i64; 2] {
    type Out = &'a i64;
    fn keep(self) -> &'a i64 with {} { self[1] }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let x: i64 = 5;
    let y: i64 = 6;
    out.line((&x, 1u8).keep())?;                // expect: 5
    out.line([&x, &y].keep())?;                 // expect: 6
    Ok(())
}
