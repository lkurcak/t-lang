// What a `Condvar`'s closure may do, `wait` does.
use core::sync::{Condvar, Mutex};

fn next(c: &Condvar, m: &Mutex<Option<u32>>) -> u32 with {} {
    c.wait(m, |x| Some(x.unwrap())) // error: panic
}

fn main() {
    let _ = next(&Condvar::new(), &Mutex::new(Some(1)));
}
