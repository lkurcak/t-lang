// What's in the mutex can't get out of the closure: another thread may
// have it by then.
use core::sync::{Condvar, Mutex};

fn main() {
    let m = Mutex::new(1u32);
    let r: &mut u32 = Condvar::new().wait(&m, |x| Some(x)); // error: lifetime
    *r = 2;
}
