// The closure calls `g`, whose effects are inferred, so whether it fits
// the bound is known only once `g`'s are: the error is made then, and says
// why the proof of `+` in the closure failed. Checked at once, `g` is
// checked on a thread, and what it found of that is sent with what's said
// of it (docs/121-errors-at-once.md).
fn call_total<F: Fn(u8) -> u8 with {} + Discard>(f: F, x: u8) -> u8 with {} { f(x) }

fn g(x: u8) -> u8 {
    if x == 0 {
        return 0;
    }
    call_total(|y| g(y) + 1, x - 1)
}

fn main() {
    let _ = g(3);
}
// error: required condition: the result of `+` must fit in `u8`
