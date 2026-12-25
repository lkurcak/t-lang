//! Threads that wait, for `tests/extern.rs`, which runs this compiled, on
//! Linux's futexes and on what other systems have: `waits long`, each
//! thread for half a second, in each way there is, which should take next to
//! none of a processor's time; and `waits often`, more of them than most
//! machines run at once, where a wake that's missed leaves it waiting for
//! ever.

use alloc::deque::Deque;
use alloc::list::List;
use core::num::wrapping_add;
use core::sync::{Atomic, Barrier, Condvar, Mutex};
use core::time::Duration;
use std::io::{Error, Stdout};
use std::thread::Threads;
use std::time::Clock;

const MANY: u32 = 24;

fn long(threads: &Threads, clock: &Clock, out: &mut Stdout) -> Result<(), Error> with alloc {
    let at = Atomic::new(0u32);
    let held = Mutex::new(0u32);
    let meet = Barrier::new(4);
    let open = Mutex::new(false);
    let opened = Condvar::new();
    let mut waiting = List::new();
    held.lock(|n| {
        for _ in 0..3u8 {
            waiting.push(threads.spawn(|| {
                let _ = at.wait(0);
            }));
            waiting.push(threads.spawn(|| held.lock(|n| *n = wrapping_add(*n, 1))));
            waiting.push(threads.spawn(|| {
                let _ = meet.wait();
            }));
            waiting.push(threads.spawn(
                || opened.wait(&open, |o| if *o { Some(()) } else { None }),
            ));
        }
        clock.sleep_until(clock.now().add(Duration::from_millis(500)));
        *n = 1;
    });
    at.store(1);
    at.wake_all();
    let _ = meet.wait();
    open.lock(|o| *o = true);
    opened.wake_all();
    for w in waiting {
        w.join();
    }
    out.line(&held.into_inner())
}

/// Each of `MANY` threads takes `held` 1,000 times.
fn turns(threads: &Threads) -> u32 with alloc {
    let held = Mutex::new(0u32);
    let mut all = List::new();
    for _ in 0..MANY {
        all.push(threads.spawn(|| {
            for _ in 0..1000u32 {
                held.lock(|n| *n = wrapping_add(*n, 1));
            }
        }));
    }
    for t in all {
        t.join();
    }
    held.into_inner()
}

/// `MANY` threads meet 300 times: how often one was told it came last, or
/// found some that hadn't come.
fn rounds(threads: &Threads) -> (u32, u32) with alloc {
    let meet = Barrier::new(MANY as usize);
    let come = Atomic::new(0u32);
    let last = Atomic::new(0u32);
    let wrong = Atomic::new(0u32);
    let mut all = List::new();
    for _ in 0..MANY {
        all.push(threads.spawn(|| {
            for round in 1..=300u32 {
                let _ = come.fetch_add(1);
                if meet.wait() {
                    let _ = last.fetch_add(1);
                }
                if come.load() != round * MANY {
                    let _ = wrong.fetch_add(1);
                }
                let _ = meet.wait();
            }
        }));
    }
    for t in all {
        t.join();
    }
    (last.load(), wrong.load())
}

#[derive(Discard, Send)]
struct Jobs { left: Deque<u32>, over: bool }

/// Half of `MANY` threads give 500 jobs each to the other half, in a queue
/// that holds one: what the jobs come to.
fn jobs(threads: &Threads) -> u32 with alloc {
    let q = Mutex::new(Jobs { left: Deque::new(), over: false });
    let more = Condvar::new();
    let room = Condvar::new();
    let mut givers = List::new();
    let mut takers = List::new();
    for _ in 0..MANY / 2 {
        givers.push(threads.spawn(|| {
            for job in 1..=500u32 {
                room.wait(&q, |q| {
                    if !q.left.is_empty() {
                        return None;
                    }
                    q.left.push_back(job);
                    Some(())
                });
                more.wake_one();
            }
        }));
        takers.push(threads.spawn(|| {
            let mut sum = 0u32;
            loop {
                let job = more.wait(
                    &q,
                    |q| match q.left.pop_front() {
                        None if !q.over => None,
                        job => Some(job),
                    },
                );
                let Some(job) = job else {
                    return sum;
                };
                room.wake_one();
                sum = wrapping_add(sum, job);
            }
        }));
    }
    for g in givers {
        g.join();
    }
    q.lock(|q| q.over = true);
    more.wake_all();
    let mut sum = 0u32;
    for t in takers {
        sum = wrapping_add(sum, t.join());
    }
    sum
}

/// Two threads that each wait for the other, 20,000 times.
fn play(ball: &Atomic<u32>, mine: u32) {
    loop {
        let n = ball.load();
        if n == 20000 {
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

/// A hundred threads each wait for a number of their own, more of those than
/// the runtime has places to keep who sleeps, so that some share one: what
/// they find, added up. One thread is woken at each.
fn doors(threads: &Threads) -> u32 with alloc {
    let mut doors: List<Atomic<u32>> = List::new();
    for _ in 0..100u8 {
        doors.push(Atomic::new(0u32));
    }
    let come = Atomic::new(0u32);
    let here = &come;
    let mut all = List::new();
    for door in doors.iter() {
        all.push(threads.spawn(move || {
            let _ = here.fetch_add(1);
            door.wait(0)
        }));
    }
    while come.load() != 100 {
        core::sync::spin();
    }
    // The last first, as it's not the one that has slept longest.
    for door in doors.iter().rev() {
        door.store(1);
        door.wake_one();
    }
    let mut sum = 0u32;
    for t in all {
        sum = wrapping_add(sum, t.join());
    }
    sum
}

fn often(threads: &Threads, out: &mut Stdout) -> Result<(), Error> with alloc {
    out.line(&turns(threads))?;
    let (last, wrong) = rounds(threads);
    out.line(&f"{last} {wrong}")?;
    out.line(&jobs(threads))?;
    let ball = Atomic::new(0u32);
    let other = threads.spawn(|| play(&ball, 1));
    play(&ball, 0);
    other.join();
    out.line(&ball.load())?;
    out.line(&doors(threads))
}

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let mut out = os.stdout;
    match os.args.get(0) {
        Some("long") => long(&os.threads, &os.clock, &mut out),
        _ => often(&os.threads, &mut out),
    }
}
