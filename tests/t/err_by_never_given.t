// The call itself would give something back, but it's never made.
fn stop() -> ! { panic("stop") }
fn low(_n: u32) with {} ends {}
fn main() {
    by low(stop());
}
// error: what's after `by` never gives anything back, so it proves nothing: code after it would never run, if it were run
