// A nested function's bounds are its own. Its `F: Fn() -> u8` stayed in
// scope in the function around it, from its end on, in place of that
// function's `F: Fn() -> u64`: `f()` was a `u8` there, and a `u64` ran as
// one (retrospective 27; since 0.8.0 or before).
fn outer<F: Fn() -> u64 + Discard>(f: F) -> u8 {
    fn inner<F: Fn() -> u8 + Discard>(g: F) -> u8 { g() }
    let x: u8 = f();
    x + inner(|| 1)
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&outer(|| 1000000000000u64))?;
    Ok(())
}
// error: expected `u8`, found `u64`
