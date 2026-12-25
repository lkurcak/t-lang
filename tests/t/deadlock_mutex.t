// A mutex locked again in the closure that has it waits for ever. The
// interpreter says so, where the program locks it, not in the library.
use core::sync::Mutex;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let m = Mutex::new(1u32);
    out.line(&"before")?; // expect: before
    let n = m.lock(|_x| m.lock(|y| *y)); // error: deadlock: every thread is waiting for another, so none will ever go on
    out.line(&n)
}
