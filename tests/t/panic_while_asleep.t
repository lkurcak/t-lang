// A panic stops the program, whichever thread it's in, while others sleep:
// at a mutex, a barrier, a condvar and an atomic.
use core::sync::{Atomic, Barrier, Condvar, Mutex};

fn main(os: std::Os) with {alloc, panic} {
    let at = Atomic::new(0u32);
    let m = Mutex::new(());
    let c = Condvar::new();
    let b = Barrier::new(2);
    let one = os.threads.spawn(|| m.lock(|_u| at.wait(0)));
    let two = os.threads.spawn(|| m.lock(|_u| ()));
    let three = os.threads.spawn(|| b.wait());
    let four = os.threads.spawn(|| c.wait(&Mutex::new(()), |_u| Option::<u32>::None));
    let five = os.threads.spawn(
        || {
            for _ in 0..100u8 {
                core::sync::spin();
            }
            // error: panicked: enough
            panic("enough");
        },
    );
    let _ = one.join();
    two.join();
    let _ = three.join();
    let _ = four.join();
    five.join();
}
