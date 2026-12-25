# Step 141: waiting asleep

Code: `Atomic::<u32>::wait`, `wake_one` and `wake_all`, `Mutex`, `Barrier`
and `Condvar` in `core/sync.t`; `Sleep` and `Wake` in `src/intrinsic.rs`,
run by `Interp::sleep`, `Interp::wake` and `Interp::deadlock` in
`src/interp/threads.rs`, and written out in `src/cgen.rs` and
`src/cgen/hosted.h` (`t_sleep`, `t_wake`); `interp::run_shuffled`, for
`tests/generated/waiting.rs`.

Since threads came (docs/41-threads.md), one that waited for another looked
again and again until it was done. That's the quickest way to wait for
something that's nearly there, and it keeps a core busy the whole time.
t-life's pool waits at a barrier between frames, and while the game is
paused: 75 seconds of a processor's time in 4.7 on a terminal, on a machine
that lets it have 16 cores. t-grep's threads wait for the walk to find them
files: 48 of them took 24 seconds of a processor's time over what four did in 1.5.

Now a thread that waits sleeps, and the one it waits for wakes it. A
`Mutex` and a `Barrier` do that with nothing changed in the programs that
use them, and there are two new ways to wait. A `Condvar` waits for what's
in a mutex to be as the thread wants it:

```rust
use alloc::deque::Deque;
use core::sync::{Condvar, Mutex};

#[derive(Discard, Send)]
struct Jobs { left: Deque<u32>, over: bool }

/// The next job, or that there will be none; `None` while one may come.
fn next(j: &mut Jobs) -> Option<Option<u32>> {
    match j.left.pop_front() {
        None if !j.over => None,
        job => Some(job),
    }
}

/// Does the jobs that come to `jobs`, until there will be no more.
fn work(jobs: &Mutex<Jobs>, more: &Condvar) -> u32 {
    let mut done = 0u32;
    while let Some(job) = more.wait(jobs, next) {
        done = core::num::wrapping_add(done, job);
    }
    done
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let jobs = Mutex::new(Jobs { left: Deque::new(), over: false });
    let more = Condvar::new();
    let worker = os.threads.spawn(|| work(&jobs, &more));
    for job in 1..=4u32 {
        jobs.lock(|j| j.left.push_back(job));
        more.wake_one();
    }
    jobs.lock(|j| j.over = true);
    more.wake_all();
    let mut out = os.stdout;
    out.line(&worker.join()) // expect: 10
}
```

## Waiting at an atomic

What the others are made of is a wait for an `Atomic<u32>` to change:

```rust
use core::sync::Atomic;

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let door = Atomic::new(0u32);
    let guest = os.threads.spawn(|| door.wait(0));
    door.store(3);
    door.wake_all();
    let mut out = os.stdout;
    out.line(&guest.join()) // expect: 3
}
```

`a.wait(v)` waits while what's in `a` is `v`, and gives back what's there
instead: at once, if it's something else already. `a.wake_one()` wakes one
of the threads that wait at `a`, and `a.wake_all()` all of them. Whoever
changes `a` has to wake them, after the change: an atomic that woke whoever
waits at each `store` would make every `store` pay for it, though hardly any
has someone waiting.

That a thread which is about to sleep can't miss the wake is what makes this
more than a `spin` with a rest in it. The thread says what it saw, `v`, and
the system looks whether that's still there and puts it to sleep in one
step (W1). A change that comes in between is seen, and it doesn't sleep.

It's C++20's `atomic::wait`, which is Linux's *futex* with a loop around it.
It's of a `u32` alone, as that's what every system can wait at.

## A `Mutex`

`Mutex` is Ulrich Drepper's, from *Futexes Are Tricky*. Its `state` is 0
while no thread has it, 1 while one has, and 2 while one has and others may
be asleep:

```text
if self.state.compare_swap(0, 1) != 0 {
    while self.state.swap(2) != 0 { self.state.sleep(2, LOOKS); }
}
let r = f(..);
if self.state.swap(0) == 2 { self.state.wake_one(); }
```

A mutex that nobody else wants is one change to take and one to give back,
as before, and asks the system nothing.

## A `Condvar`

`c.wait(&m, f)` calls `f` with what's in `m`, as `m.lock(f)` does, until it
gives `Some`, and gives back what's in that. After each `None` the thread
sleeps, without `m`, until `c.wake_one()` or `c.wake_all()`.

In C and in Rust, a thread takes a lock, looks, and calls `wait` with the
lock, in a loop, as it may wake with nothing changed. Who forgets the loop
has a program that works until it doesn't. In T, a lock is held just while
a closure runs, so there's no lock to hand to `wait`; and the closure that
looks is what `wait` is given, so the loop is `wait`'s, and there's none to
forget. What `f` found leaves with it in the `Some`: a job is taken from the
queue by the look that finds it, and nobody can take it in between.

What's in the mutex can't leave `f` by reference, as it can't leave
`lock`'s closure, and what `f` may do, `wait` does.

Whoever changes what others may be waiting for calls `wake_one`, for
something that one thread can use, or `wake_all`, for what all should see.
It can be called with the mutex held or not. After `lock` is best, as then
the thread that wakes finds the mutex free.

## When nobody will wake them

If each thread waits for another, none will ever go on. A compiled program
is stuck. The interpreter knows which threads can run, so it knows, and says
where each waits, in the program's own code:

```rust,error
use core::sync::Mutex;

fn main() {
    let m = Mutex::new(1u32);
    m.lock(|_x| m.lock(|y| *y = 2)); // error: deadlock: every thread is waiting for another
}
```

It said so of threads that join each other, but a thread that waited for a
mutex spun, and so always could run.

## How they sleep

`sleep` is an intrinsic of core's own. It may come back for no reason, as
what a system offers may, so everything over it looks again.

- **On Linux**, a futex: `FUTEX_WAIT_PRIVATE` and `FUTEX_WAKE_PRIVATE`.
- **Elsewhere**, which is macOS, a list of the threads that sleep, each on
  its own condition variable, by the address they wait at, in 64 lists,
  each with a lock (`t_beds`). It's plain POSIX, and the tests run it on
  Linux too, compiled with `-DT_NO_FUTEX`.
- **On the freestanding target** there's no system to sleep in, and T has no
  threads there. A program whose platform has some, or an interrupt that
  gives a mutex back, waits by looking again, as before.
- **In the interpreter**, a thread that's asleep has no turns until it's
  woken.

Either way there's a count of the threads that sleep, or are about to, by
address in 64 places. While it's 0, a wake has nobody to wake, and asks the
system nothing: it's one look at the count.

To fall asleep and be woken takes some microseconds, and many a wait is over
before that. So before it sleeps, a thread looks a few times whether what
it waits for is there, with a `spin` each time, and how often is said by
who waits:

- **A mutex and an atomic, 10 times.** Without a look, two threads that take
  turns at a mutex took three times as long as before; with 4, 10, 20, 40 or
  100, they took the same.
- **A barrier, 100.** Its threads work in short rounds, and those that come
  late are seldom far behind. With 8, sixteen threads took 26 milliseconds
  for 5,000 generations of a board of 64 by 64, and with 100 they took 15.
- **A condvar, none.** What it waits for is work, which may be long in
  coming, and there may be many who wait for it: t-grep's 48 threads took
  2.5 seconds of a processor's time without a look, 6.1 with 10, and 35 with
  100, and 0.42, 0.53 and 0.78 seconds in all.

## What it's worth

Before is 0.148.0, and now is 0.149.0, on a machine that runs 64 threads at
once. t-life plays on a terminal for 4.8 seconds, and this is how much of a
processor's time it takes:

| t-life on a terminal | before | now |
|---|---:|---:|
| paused | 119 s | 0.09 s |
| running | 168 s | 0.66 s |

t-grep looks for `PM_RESUME` in 92,110 files, with its queue's `spin` before,
and a `Condvar` now. In seconds, how long it takes, and of a processor's time:

| t-grep, threads | before | now | now, as on macOS |
|---:|---:|---:|---:|
| 4 | 0.38, 1.5 | 0.38, 1.5 | 0.39, 1.5 |
| 12 | 0.38, 4.5 | 0.41, 2.3 | 0.46, 2.5 |
| 48 | 0.61, 23.6 | 0.44, 2.9 | 0.69, 3.7 |
| 64 | 0.76, 29.6 | 0.46, 3.1 | 0.76, 3.5 |

It isn't quicker everywhere. t-life's pool, when it does nothing but work
out generations, has some twenty microseconds of work for each thread
between one meeting and the next, on a board of 512 by 512. With more than
16 threads, some are asleep by the time the last has come, and waking them
takes about as long as the work does. In milliseconds, for 300 generations,
the median of 12 runs:

| t-life's pool, threads | before | now |
|---:|---:|---:|
| 24 | 12 | 16 |
| 32 | 12 | 18 |
| 40 | 14 | 18 |
| 64 | 18 | 25 |

At 8 and 16 threads, and on a board of 2048 by 2048, it's level. So is a
mutex, but for 48 threads that do nothing but take one: 43 milliseconds
before, and 67 now.

## Why it's sound

- **W0 (sleeping means nothing).** As `spin` does, `sleep` changes nothing
  and tells its caller nothing: whoever comes back from it looks again, and
  goes by what it sees. So whatever a system does with it, the worst that
  can come of it is a thread that waits too long, never a value of the wrong
  type, or two threads in one mutex. That one thread at a time has a mutex
  is still lemma Z2 of docs/41-threads.md: a thread has it from when it
  changed `state` from 0, by its own `compare_swap` or `swap`, until it puts
  0 there, and nobody else does either in between.
- **W1 (a wake isn't missed).** Say a thread sleeps at `a` if `v` is there,
  and another puts something else there, and then wakes whoever's at `a`.
  Then the first doesn't sleep on past that wake. The system looks at `a`
  and puts the thread to sleep in one step, as far as any wake at `a` can
  tell: the futex's own lock is held, or the list's, or the interpreter's
  baton. If that step comes before the wake, the thread is asleep by then,
  and is found. If it comes after, so after the change, it finds something
  other than `v`, and doesn't sleep. The count doesn't change this. The
  thread adds itself to the count, and then looks; the other makes its
  change, and then reads the count. If it read a count without the thread
  in it, then in the one order that all atomic operations have, the change
  came before the count, and the count before the look. So the look sees
  the change. (Linux's look isn't one of the program's atomic operations,
  so it isn't in that order by itself. But Linux keeps a count of its own of
  who's about to sleep, for the same reason, and has a full barrier between
  that and the look, so what the thread did before it is seen by then.)
- **W2 (a mutex wakes whoever sleeps).** Whenever a thread is asleep at a
  mutex, either `state` is 2, or some thread is awake that's about to put 2
  there or to wake one. A thread sleeps only while `state` is 2, having put
  it there. Only the thread that has the mutex changes a 2 to anything
  else: to 0, and it then wakes one; and 1 is put there only in place of a
  0. The one that's woken puts 2 there whether or not it finds the mutex
  free, so the next to give it back wakes one too. And if there was none to
  wake, none was asleep.
- **W3 (a barrier lets all go).** The last to come changes `round` and then
  wakes all, so by W1 no thread sleeps on at the round that's over. It put
  `here` back to 0 before that, so those that go on, and come again, are
  counted from 0. And `round` can't have gone all the way round while a
  thread waited, as it can't change again until that thread has come.
- **W4 (a condvar wakes whoever would look in vain).** `wait` reads
  `woken`, looks, and sleeps if `woken` is what it was. Say the look was in
  vain, and then another thread changes what's in the mutex, and wakes.
  The mutex puts the look before the change, so `woken` was read before the
  wake added one to it. So the thread isn't asleep yet, and doesn't sleep,
  or it is, and is among those one is woken of. If `wake_one` wakes another
  in its place, that one looks after the change: one thread has seen it,
  which is all that `wake_one` promises. To look as it was, `woken` would
  have to be added to exactly 2^32 times between the read and the sleep.
  That's twenty seconds of nothing but wakes while one thread looks, and what
  comes of it is a wake that's missed (W0).
- **W5 (nobody waits at what's gone).** Whoever waits or wakes holds a `&`
  to the atomic, so it's there. That's a known trap in C: a thread that
  gives back a mutex may find it freed before it has woken the next. Here
  the `&self` of `lock` lives until `lock` is done, and whoever frees the
  mutex needs that over, by the borrow checker, or by a join, which waits.

Lemmas W1 to W4 say in what order things go, which is just what a test that
passes can't show, since a machine takes the usual order. So
`tests/generated/waiting.rs` runs its programs in the interpreter 400 times,
drawing at random, at each atomic operation, who goes on, which of the
threads that sleep is woken by a `wake_one`, and, now and then, that a sleep
is over before it began (`run_shuffled`). There a missed wake is a deadlock,
which the interpreter finds. The honest programs, core's own and the same in
the program's words, always end, and with the right answer. Eleven others
each have one thing wrong: the wake before the change, one woken where all
should be, a 1 where a 2 belongs, `woken` read after the look. Each goes
wrong in some of those orders, the rarest in about 7 of 100.

## Decisions

- **D1. Waiting is an atomic's method**, as in C++20, and not a type of its
  own, or a function of an address: what's waited for is a change of an
  atomic, and the value it's to change from is what makes W1 hold.
- **D2. `wait` gives back only once the value isn't `v`.** What systems have
  may come back sooner, and so may C's and Rust's condition variables, which
  is a trap laid for each program over again. Who wants to look at something
  else each time has `Condvar`.
- **D3. `Condvar` is the name**, which most know it by, rather than a word
  of T's own for what's the same thing. Its methods are `wake_one` and
  `wake_all`, as an atomic's are, not `notify_one`: they do the same.
- **D4. `Condvar::wait` is given the mutex each time**, as in Rust. A type
  that has both in it would need no `&m`, but a queue that holds only so
  many has one mutex and two condvars: one for more, one for room.
- **D5. How often to look first is said by who waits**, in core, and not
  one number for all: the best for a barrier is the worst for a queue.
- **D6. macOS sleeps on POSIX's condition variables**, not on its own
  futexes: `os_sync_wait_on_address` came with macOS 14.4, and
  `__ulock_wait`, before it, is private. A build that needs the first would
  fail on the systems before.
- **D7. The platform has no function to sleep by** (docs/39-freestanding.md).
  Each platform would have to write one, and none has threads yet.
- **D8. A deadlock is no effect.** `with {}` says that a function doesn't
  panic, not that it ends (docs/138-ends.md): one that waits doesn't say
  that it `ends`, and a deadlock is a way not to.

## What it doesn't do

- **Wait until a time.** A `wait` that gives up at a deadline needs the
  clock, which is std's, once a program wants one.
- **Say whose turn it is.** A thread that comes just as a mutex is given back
  may take it before one that has slept there for long, as in most systems:
  handing it to the sleeper would have all wait while it wakes.
- **Channels, `RwLock` and `Once`** can be written with these in a library.
- **Sleep where a program spins.** `spin` is as it was, for a wait that's soon
  over. A loop around it that isn't can be an atomic's `wait`.

## Exercises

1. In `Mutex`, let a thread that was woken put 1 in place of 2. Find three
   threads and an order in which one of them sleeps for ever.
2. Why does the barrier wake all *after* it changes `round`? And why does it
   put `here` back to 0 before?
3. Write a semaphore, of which `take` waits until there's one left and takes
   it, and `give` gives one back: with an `Atomic<u32>`, and then with a
   `Mutex` and a `Condvar`. Which wakes too many?
4. A queue that holds one job, with one condvar for both who waits for a job
   and who waits for room. Show that `wake_one` isn't enough.
5. Make a `Once<T>`: a value worked out by the first thread that asks for
   it, while the others sleep.

## Reading

- Ulrich Drepper, *Futexes Are Tricky* (2011): three mutexes, of which the
  first two are wrong or slow. The third is this one.
- Hubertus Franke, Rusty Russell and Matthew Kirkwood, *Fuss, Futexes and
  Furwocks: Fast Userlevel Locking in Linux* (Ottawa Linux Symposium 2002).
- C. A. R. Hoare, *Monitors: An Operating System Structuring Concept* (1974),
  and Per Brinch Hansen's conditional critical regions, `region v when B do
  S`, which is nearer to what `Condvar::wait` is here.
- Filip Pizlo, *Locking in WebKit* (2016): how long to look before sleeping,
  measured, and locks of one byte over a table of who sleeps where.
- Mara Bos, *Rust Atomics and Locks* (2023), chapters 8 and 9: what each
  system has, and a mutex and a condvar built on it.
