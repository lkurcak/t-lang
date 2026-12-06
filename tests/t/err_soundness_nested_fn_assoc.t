// A nested function's bound says its `G`'s `Out` is a `u8`; the function
// around it says its own `G`'s is a `u64`, which it still is after the
// nested one (retrospective 27).
trait Give {
    type Out;
    fn give(&self) -> Self::Out;
}

impl Give for u64 {
    type Out = u64;
    fn give(&self) -> u64 { *self }
}

impl Give for u8 {
    type Out = u8;
    fn give(&self) -> u8 { *self }
}

fn outer<G: Give<Out = u64>>(g: &G) -> u8 {
    fn inner<G: Give<Out = u8>>(h: &G) -> u8 { h.give() }
    let x: u8 = g.give();
    x + inner(&1u8)
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&outer(&1000000000000u64))?;
    Ok(())
}
// error: expected `u8`, found `u64`
