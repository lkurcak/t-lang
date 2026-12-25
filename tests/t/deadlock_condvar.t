// A thread that nobody wakes: the wake came before what it waits for, and
// it had looked. `main` waits for it to end, and it waits to be woken.
use core::sync::{Atomic, Condvar, Mutex};

fn main(os: std::Os) with alloc {
    let there = Mutex::new(false);
    let come = Condvar::new();
    let looked = Atomic::new(false);
    let guest = os.threads.spawn(|| {
        come.wait(&there, |t| {
            looked.store(true);
            if *t { Some(()) } else { None }
        })
    });
    while !looked.load() {
        core::sync::spin();
    }
    come.wake_all();
    for _ in 0..100u8 {
        core::sync::spin();
    }
    there.lock(|t| *t = true);
    guest.join(); // error: deadlock: every thread is waiting for another, so none will ever go on
}
