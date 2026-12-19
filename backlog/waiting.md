[← Backlog](../BACKLOG.md)

# Waiting without spinning

A thread of T's that waits spins: `Mutex::lock` and `Barrier::wait` call `core::sync::spin`
again and again, a `sched_yield` on the hosted target, and there's no `Condvar`, no parking and
no barrier that sleeps ("Sleeping" in `docs/75-waiting-and-copying.md`, which needs the operating
system's futexes or the like). Three programs pay for it:

- **t-grep**: a thread that finds the queue of files empty, with the walk still going, spins.
  Compiled, it costs little: on Linux's tree, 12 threads used 38.6 s of CPU where one used 36.6.
  Interpreted, threads take turns, and eleven spinning take eleven turns of every twelve:
  `apple tests/tree` takes 2.1 s on one thread and 7.3 s on twelve. Its `tests/run.sh` runs only
  the runs on `tests/tree` interpreted. And compiled, on more threads than the machine gives the
  program (this container allows 16 cores' time), it's slower than on 12: on Linux's tree,
  `-j64 -c PM_RESUME` takes 4.2 s and 72 s of CPU, where `-j12` takes 3.2 and 39, and the walk
  alone, `-j64 -l '^'`, 1.7 s and 41 s of CPU, where `-j12` takes 0.24 and 2.9. Its default is at
  most 12 threads, as ripgrep's is.
- **t-life**: its pool's threads wait at a `Barrier` between frames and while paused, 75 s of CPU
  in 4.7 s on a terminal (`backlog/t-life-pool-spins.md`, whose own fix is to `spawn` there).
- **t-metal**: `uart::get` and `sleep` poll, 5 s of CPU in 5 s at the prompt; a `wfi` is its own
  fix, on a machine with no operating system, and stays its.

What to build is the step's: a wait on an atomic's value and a wake of those waiting
(`futex` on Linux, `WaitOnAddress` on Windows, `os_sync_wait_on_address` or `__ulock_wait` on
macOS), as C++20's `atomic::wait` and Rust's `parking_lot` rest on, under a `Mutex` that sleeps
once it has spun a little, a `Condvar` and a barrier that sleeps; on the freestanding target, a
platform's function that may only spin. In the interpreter, a thread that waits gives up its
turns until it's woken.
