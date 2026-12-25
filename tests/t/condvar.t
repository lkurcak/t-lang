// A `Condvar`: threads sleep until what's in a `Mutex` is as they want it.
// `wait` calls its closure with what's there until it gives `Some`, and
// gives back what's in that: here the next job of a queue, `None` once
// there will be no more, and a place in one that holds only so many.
use alloc::boxed::Box;
use alloc::deque::Deque;
use alloc::list::List;
use core::num::wrapping_add;
use core::sync::{Condvar, Mutex};

const ROOM: usize = 4;

#[derive(Discard, Send)]
struct Jobs { left: Deque<Box<u32>>, over: bool }

#[derive(Discard, Sync)]
struct Queue { jobs: Mutex<Jobs>, more: Condvar, room: Condvar }

impl Queue {
    fn new() -> Queue {
        Queue {
            jobs: Mutex::new(Jobs { left: Deque::new(), over: false }),
            more: Condvar::new(),
            room: Condvar::new(),
        }
    }

    /// Puts `job` in, once there's room.
    fn give(&self, job: u32) with alloc {
        self.room.wait(&self.jobs, |q| {
            if q.left.len() >= ROOM {
                return None;
            }
            q.left.push_back(Box::new(job));
            Some(())
        });
        self.more.wake_one();
    }

    /// Says there will be no more.
    fn over(&self) {
        self.jobs.lock(|q| q.over = true);
        self.more.wake_all();
    }

    /// The next, or `None` once it's over and none is left. What `wait` gives
    /// back needn't be `Copy`.
    fn next(&self) -> Option<Box<u32>> with {} {
        let mut looks = 0u32;
        let job = self.more.wait(&self.jobs, |q| {
            looks = wrapping_add(looks, 1);
            match q.left.pop_front() {
                None if !q.over => None,
                job => Some(job),
            }
        });
        self.room.wake_one();
        job
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let q = Queue::new();
    let queue = &q;
    let threads = &os.threads;
    let mut takers = List::new();
    for _ in 0..3u8 {
        takers.push(threads.spawn(move || {
            let mut sum = 0u32;
            while let Some(job) = queue.next() {
                sum = wrapping_add(sum, *job);
            }
            sum
        }));
    }
    let other = threads.spawn(move || {
        for i in 501..=1000u32 {
            queue.give(i);
        }
    });
    for i in 1..=500u32 {
        q.give(i);
    }
    other.join();
    q.over();
    let mut sum = 0u32;
    for t in takers {
        sum = wrapping_add(sum, t.join());
    }
    let mut out = os.stdout;
    out.line(&sum)?;              // expect: 500500
    out.line(&q.next().is_none()) // expect: true
}
