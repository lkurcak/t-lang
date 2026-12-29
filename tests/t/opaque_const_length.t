// An array whose length is a const, behind an `impl`: a copy says `[u8; 3]`
// of it as of any other (`Cx::concrete`).
const N: usize = 3;
trait Read {
    fn read(&self) -> usize;
}
impl<const K: usize> Read for [u8; K] {
    fn read(&self) -> usize { self.len() }
}
fn bytes() -> impl Read + Discard {
    let a: [u8; N] = core::array::from_fn(|i| if i == 1 { 7 } else { 0 });
    a
}
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let a = bytes();
    out.line(a.read())?; // expect: 3
    let b = bytes();
    let c = move || b.read();
    out.line(c())?; // expect: 3
    Ok(())
}
