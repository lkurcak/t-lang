// A static is the program's, one place: on the GPU it'd be another, and
// every thread's at once. So a kernel touches only what its arguments
// reach, through a call and a closure too.
use core::sync::Atomic;

static SEEN: Atomic<u64> = Atomic::new(0);

fn note() -> u64 { SEEN.fetch_add(1) }

#[kernel]
fn k(i: usize, o: &mut u64) {
// error: a kernel has no effects, and `k` has `global`
    let f = || note();
    *o = f() + (i as u64 & 1);
}

fn main() {}
