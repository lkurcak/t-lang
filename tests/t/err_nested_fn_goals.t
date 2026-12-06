// What the function around a nested one is still waiting to know of its
// types is kept past the nested one: `out(n)` is a `bool` only if `n` is a
// `u8`, which isn't known until `n` turns out to be an `i64`. It was
// dropped at the nested function, and the borrow checker stopped at a
// `bool` that was an `i64` (retrospective 27).
trait Give {
    type Out;
    fn give(self) -> Self::Out;
}

impl Give for u8 {
    type Out = bool;
    fn give(self) -> bool { self > 0 }
}

impl Give for i64 {
    type Out = i64;
    fn give(self) -> i64 { self }
}

fn out<G: Give>(g: G) -> G::Out { g.give() }

fn outer() -> bool {
    let n = 5;
    let x: bool = out(n);
    fn inner() {}
    inner();
    let m: i64 = n;
    let _ = m;
    x
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&outer())?;
    Ok(())
}
// error: expected `bool`, found `i64`
