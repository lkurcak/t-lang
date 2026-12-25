// A thread sleeps until what's in an `Atomic<u32>` changes, and whoever
// changes it wakes it: `wait` gives back what's there instead of what it's
// told, at once if that's there already. It has no effects, so a function
// that says it does nothing (`with {}`) can wait.
use core::num::wrapping_add;
use core::sync::Atomic;

/// Adds one to `ball` each time it's `mine`, 0 for the even ones and 1 for
/// the odd, until it's at 2,000.
fn play(ball: &Atomic<u32>, mine: u32) with {} {
    loop {
        let n = ball.load();
        if n == 2000 {
            return;
        }
        if n % 2 == mine {
            ball.store(wrapping_add(n, 1));
            ball.wake_one();
        } else {
            let _ = ball.wait(n);
        }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let ball = Atomic::new(0u32);
    out.line(&ball.wait(7))?; // expect: 0
    let other = os.threads.spawn(|| play(&ball, 1));
    play(&ball, 0);
    other.join();
    out.line(&ball.load())?; // expect: 2000

    // Nobody sleeps here, so there's nobody to wake.
    ball.wake_one();
    ball.wake_all();

    // One waits for one thing, and finds what came after it.
    let door = Atomic::new(0u32);
    let guest = os.threads.spawn(|| door.wait(0));
    door.store(3);
    door.wake_one();
    out.line(&guest.join()) // expect: 3
}
