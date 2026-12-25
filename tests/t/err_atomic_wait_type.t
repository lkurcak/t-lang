// A thread can sleep only at an `Atomic<u32>`, what every system can wait
// on.
use core::sync::Atomic;

fn main() {
    let done = Atomic::new(false);
    let _ = done.wait(false); // error: no method `wait`
}
