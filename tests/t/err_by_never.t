fn stop() -> ! { panic("stop") }
fn main() {
    by stop();
}
// error: what's after `by` never gives anything back, so it proves nothing: code after it would never run, if it were run
