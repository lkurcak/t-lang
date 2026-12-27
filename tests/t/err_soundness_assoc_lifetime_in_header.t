// And it's borrowed as long as what's kept of it.
trait Keep { type Out; fn keep(self) -> Self::Out with {}; }

impl<'a> Keep for (&'a i64, u8) {
    type Out = &'a i64;
    fn keep(self) -> &'a i64 with {} { self.0 }
}
fn main(os: std::Os) {
    let mut out = os.stdout;
    let p;
    {
        let x: i64 = 5;
        p = (&x, 1u8).keep();
    }
    let _ = out.line(p);
}
// error: `x` doesn't live long enough
