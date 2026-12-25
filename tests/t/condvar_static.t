// A `Mutex`, a `Condvar` and an `Atomic` to wait at can be statics, as
// making each is worked out while the program's compiled: here a door that
// `main` opens.
use core::sync::{Atomic, Condvar, Mutex};

static OPEN: Mutex<Option<u32>> = Mutex::new(None);
static OPENED: Condvar = Condvar::new();
static SEEN: Atomic<u32> = Atomic::new(0);

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, global} {
    let guest = os.threads.spawn(|| {
        let who = OPENED.wait(&OPEN, |o| *o);
        SEEN.store(who);
        SEEN.wake_one();
    });
    OPEN.lock(|o| *o = Some(7));
    OPENED.wake_one();
    let mut out = os.stdout;
    let who = SEEN.wait(0);
    guest.join();
    out.line(&who) // expect: 7
}
