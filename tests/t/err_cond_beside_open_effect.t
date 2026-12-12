// A function that says an effect with a condition and calls what an open
// bound gives can't say both: a condition can't be beside an effect
// parameter (docs/90-conditional-effects.md). The fix offered says them
// with no condition, which is accepted; it offered the condition kept,
// which isn't.
fn call<F: Fn() -> u8>(g: &F, n: u8) -> u8 with panic if n == 0 {
    if n == 0 {
        panic("zero");
    }
    g()
}

fn main() with panic {
    let _ = call(&|| 1, 2);
}
// error: say `with {panic, F::e}`, with no condition: one can't be beside an effect parameter or an associated effect, which may be the effect at a call
