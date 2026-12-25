//! Sharing values between threads: the two traits that say what may be
//! handed to another thread or shared with one, atomics, which can be
//! changed by several at once (see docs/38-statics.md), mutexes, which
//! let one thread at a time change what's in them (docs/41-threads.md),
//! barriers, where threads wait for each other, and `Condvar`s, where they
//! wait for what's in a mutex to change. A thread that waits sleeps
//! (docs/141-waiting.md), but for one that calls `spin`, which says it's
//! waiting and looks again (docs/75-waiting-and-copying.md).
//!
//! Statics are shared by every function that names them, and so by every
//! thread, so what's in one must be `Sync` too.

use crate::cell::Unsafe;
use crate::num::Int;
use crate::result::Result;

/// Says a type's values may be handed to another thread: moved there, to
/// be used by it alone. What isn't is what shares something that isn't
/// `Sync`: a `&Cell<i32>` handed over would let two threads change the
/// cell at once.
///
/// The integers, `bool`, `char`, `str` and functions are `Send`; a `&T`
/// is if `T` is `Sync`, a `&mut T` if `T` is `Send`, and boxes, arrays
/// and slices if what they hold is. A closure is if what it captures is.
/// A struct or enum is if it says so, with `#[derive(Send)]`, and its
/// fields are: it's only ever derived, like `Copy`, so that whether a type
/// is `Send` follows from its fields alone.
#[intrinsic]
export trait Send {}

/// Says a type's values may be shared with another thread, by `&`:
/// nothing in one changes through a `&`, or only atomically. A `Cell`
/// isn't, nor is an arena; an `Atomic` is.
///
/// The integers, `bool`, `char`, `str` and functions are `Sync`; a `&T`
/// or `&mut T` is if `T` is, and boxes, arrays and slices if what they
/// hold is. A closure is if what it captures is. A struct or enum is if it
/// says so, with `#[derive(Sync)]`, and its fields are.
#[intrinsic]
export trait Sync {}

/// Says values of a type can be atomic: the integers and `bool`, what the
/// machine reads and writes in one step. It's sealed: they're all there
/// are.
export sealed trait Atom: Copy + Eq {}

impl<T: Int> Atom for T {}

impl Atom for bool {}

/// A value that can be changed through a shared reference, `&Atomic<T>`,
/// by several threads at once: each change is one step, which no thread
/// sees half of, and all threads see all of them in one order, the same
/// for all (they're *sequentially consistent*; there are no weaker
/// orderings).
///
/// Like a `Cell`, nothing ever points into it: what's in it is only copied
/// out, and the checker's logic never looks inside, as another thread may
/// change it between any two steps. It's an `Unsafe`, so it's invariant in
/// `T`, and never `Copy`: a copy would be a second atomic, which a change
/// to the first doesn't change. It's `Sync`, against its field, as each
/// change is atomic: the `unsafe impl` below is that promise, which the
/// machine keeps (lemma Y7 of docs/38-statics.md).
///
/// ```
/// use core::sync::Atomic;
///
/// static CALLS: Atomic<u32> = Atomic::new(0);
///
/// fn call() {
///     let _ = CALLS.fetch_add(1);
/// }
///
/// fn main() {
///     call();
///     call();
///     assert_eq(&CALLS.load(), &2);
/// }
/// ```
#[derive(Discard where T: Discard, Send where T: Send)]
export struct Atomic<T: Atom> { value: Unsafe<T> }

unsafe impl<T: Atom + Send> Sync for Atomic<T> {}

impl<T: Atom> Atomic<T> {
    /// An atomic holding `value`.
    export fn new(value: T) -> Atomic<T> ends { Atomic { value: Unsafe::new(value) } }

    /// What's in it.
    #[intrinsic]
    export fn load(&self) -> T;

    /// Puts `value` in it.
    export fn store(&self, value: T) {
        let _ = self.swap(value);
    }

    /// Puts `value` in it, and gives back what was there.
    #[intrinsic]
    export fn swap(&self, value: T) -> T;

    /// Puts `new` in it if what's there is `current`, and gives back what
    /// was there, either way: whether it changed is whether that's
    /// `current`.
    #[intrinsic]
    export fn compare_swap(&self, current: T, new: T) -> T;

    /// Puts `new` in it if what's there is `current`: `Ok` with what was
    /// there if it did, `Err` with what's there if it didn't.
    export fn compare_exchange(&self, current: T, new: T) -> Result<T, T> {
        let old = self.compare_swap(current, new);
        match old == current {
            true => Ok(old),
            false => Err(old),
        }
    }

    /// Puts what's there `&` `value` in it, and gives back what was there.
    #[intrinsic]
    export fn fetch_and(&self, value: T) -> T;

    /// Puts what's there `|` `value` in it, and gives back what was there.
    #[intrinsic]
    export fn fetch_or(&self, value: T) -> T;

    /// Puts what's there `^` `value` in it, and gives back what was there.
    #[intrinsic]
    export fn fetch_xor(&self, value: T) -> T;

    /// What's in it, which is used up.
    export fn into_inner(self) -> T ends { self.value.into_inner() }

    /// A reference to what's in it, which is lent as `&mut`, so no other
    /// thread can reach it while the reference lives.
    export fn get_mut(&mut self) -> &mut T ends { self.value.get_mut() }
}

impl<T: Atom + Int> Atomic<T> {
    /// Adds `value` to what's in it, wrapping around, as `wrapping_add`
    /// does, and gives back what was there.
    #[intrinsic]
    export fn fetch_add(&self, value: T) -> T;

    /// Subtracts `value` from what's in it, wrapping around, and gives
    /// back what was there.
    #[intrinsic]
    export fn fetch_sub(&self, value: T) -> T;
}

/// How often a thread that waits looks again before it sleeps, as falling
/// asleep and being woken takes longer than many a wait (measured in
/// docs/141-waiting.md).
const LOOKS: u32 = 10;

/// `LOOKS`, at a `Barrier`: its threads work in short rounds, and those that
/// come late are seldom far behind.
const LOOKS_AT_BARRIER: u32 = 100;

impl Atomic<u32> {
    /// Waits while what's in it is `value`, and gives back what's there
    /// instead: at once, if it's something else already.
    ///
    /// The thread sleeps until it's woken, by `wake_one` or `wake_all`, so
    /// whoever changes what's in it has to wake those who wait for that:
    /// after the change, not before. If it's `value` again by the time the
    /// thread looks, it sleeps on.
    ///
    /// Of a `u32` alone, as that's what every system can sleep on.
    export fn wait(&self, value: u32) -> u32 { self.wait_looking(value, LOOKS) }

    /// `wait`, which looks `looks` times before each sleep.
    fn wait_looking(&self, value: u32, looks: u32) -> u32 with {} {
        loop {
            let now = self.load();
            if now != value {
                return now;
            }
            self.sleep(value, looks);
        }
    }

    /// Sleeps until it's woken, if what's in it is `value`: a thread that
    /// changes it and then wakes those here is never missed, whenever it
    /// comes. It may wake for no reason too, so its caller looks again.
    ///
    /// Before it sleeps it looks `looks` times, with a `spin` each time,
    /// whether what's in it is something else by now.
    #[intrinsic]
    fn sleep(&self, value: u32, looks: u32) with {};

    /// Wakes one of the threads that `wait` here, if any does: for a change
    /// that one of them can use, whichever it is.
    #[intrinsic]
    export fn wake_one(&self);

    /// Wakes all the threads that `wait` here.
    #[intrinsic]
    export fn wake_all(&self);
}

/// A value that threads take turns at: `lock` waits until no other thread
/// has it, then lends what's in it as `&mut`, for as long as the closure
/// it's given runs.
///
/// It's `Sync` if `T` is `Send`, against its fields (an `Unsafe<T>` isn't):
/// only one thread at a time reaches what's in it, so it's as if that
/// were handed from thread to thread. The `unsafe impl` below is that
/// promise, which the lock keeps (lemma Z2 of docs/41-threads.md).
///
/// It holds its value in an `Unsafe`, so it's invariant in `T`, and the
/// checker's logic never looks inside. A panic while it's locked stops
/// the whole program, so no one ever finds it locked for good, nor what's
/// in it half changed.
///
/// Locking it again in the closure `lock` runs waits for ever: the closure
/// already has what's in it.
///
/// A thread that waits for one sleeps, unless it's soon free: `state` is 0
/// while no thread has it, 1 while one has, and 2 while one has and others
/// may be asleep, whom it wakes when it's done (lemma W2 of
/// docs/141-waiting.md).
///
/// ```
/// use core::sync::Mutex;
/// use std::Os;
///
/// fn main(os: Os) {
///     let sum = Mutex::new(0u32);
///     let add = |n: u32| sum.lock(|sum| *sum = checked_add(*sum, n).unwrap());
///     let other = os.threads.spawn(|| add(1));
///     add(2);
///     other.join();
///     assert_eq(&sum.into_inner(), &3);
/// }
/// ```
#[derive(Discard where T: Discard, Send where T: Send)]
export struct Mutex<T> { state: Atomic<u32>, value: Unsafe<T> }

unsafe impl<T: Send> Sync for Mutex<T> {}

impl<T> Mutex<T> {
    /// A mutex holding `value`, not locked.
    export fn new(value: T) -> Mutex<T> ends {
        Mutex { state: Atomic::new(0), value: Unsafe::new(value) }
    }

    /// Waits until no other thread has the mutex, then calls `f` with what's
    /// in it, and gives back what `f` does. No other thread has it until
    /// `f` is done.
    export fn lock<R, F: FnOnce(&mut T) -> R>(&self, f: F) -> R with F::e {
        if self.state.compare_swap(0, 1) != 0 {
            // It's 2 from here on, even if no other thread waits: this one
            // can't tell.
            while self.state.swap(2) != 0 {
                self.state.sleep(2, LOOKS);
            }
        }
        // SAFETY: no other `as_mut` of the value, nor anything else, until
        // `state` is 0 again: a thread gets here only by changing it from 0,
        // and only `lock` reaches the value through a `&`.
        let r = f(unsafe { self.value.as_mut() });
        if self.state.swap(0) == 2 {
            self.state.wake_one();
        }
        r
    }

    /// What's in it, which is used up.
    export fn into_inner(self) -> T ends { self.value.into_inner() }

    /// A reference to what's in it, which is lent as `&mut`, so no other
    /// thread can reach it while the reference lives, and no lock is
    /// needed.
    export fn get_mut(&mut self) -> &mut T ends { self.value.get_mut() }
}

/// Where `count` threads wait for each other: each calls `wait`, and none
/// goes on until all have. It can be used again and again: once all have
/// come, the next round starts, and the next `wait` of each is of that.
///
/// A thread that waits sleeps, unless the last one soon comes.
///
/// More than `count` threads waiting in a round, or a thread that never
/// comes, keep the others waiting for ever.
#[derive(Discard, Send, Sync)]
export struct Barrier {
    count: { n: usize | n >= 1 },
    /// How many have come in this round.
    here: Atomic<usize>,
    /// Which round it is, counting from 0, round and round: only the last
    /// to come changes it.
    round: Atomic<u32>,
}

impl Barrier {
    /// A barrier for `count` threads.
    export fn new(count: { n: usize | n >= 1 }) -> Barrier ends {
        Barrier { count, here: Atomic::new(0), round: Atomic::new(0) }
    }

    /// Waits until all `count` threads have come, `true` for the one that
    /// came last, and `false` for the others: one in each round is told
    /// it's the last.
    export fn wait(&self) -> bool {
        let round = self.round.load();
        if self.here.fetch_add(1) == self.count - 1 {
            // The last: `here` is 0 again before the round changes, so
            // before any thread can see it change and come again.
            self.here.store(0);
            let _ = self.round.fetch_add(1);
            self.round.wake_all();
            true
        } else {
            let _ = self.round.wait_looking(round, LOOKS_AT_BARRIER);
            false
        }
    }
}

/// Where threads sleep until what's in a `Mutex` is as they want it: `wait`
/// for a job in a queue, say, which another thread puts there and then
/// calls `wake_one`.
///
/// Whoever changes what's in the mutex to what others may be waiting for
/// calls `wake_one` or `wake_all`, after `lock` is done. A thread that's
/// about to sleep then, having looked already, looks again: no `wake` is
/// missed (lemma W4 of docs/141-waiting.md).
///
/// ```
/// use alloc::deque::Deque;
/// use core::sync::{Condvar, Mutex};
/// use std::Os;
///
/// fn main(os: Os) {
///     let (jobs, more) = (Mutex::new(Deque::new()), Condvar::new());
///     let worker = os.threads.spawn(|| more.wait(&jobs, |q| q.pop_front()));
///     jobs.lock(|q| q.push_back(7u8));
///     more.wake_one();
///     assert_eq(&worker.join(), &7);
/// }
/// ```
#[derive(Discard, Send, Sync)]
export struct Condvar {
    /// How many times it's been woken, round and round.
    woken: Atomic<u32>,
}

impl Condvar {
    /// One that no thread waits at.
    export fn new() -> Condvar ends { Condvar { woken: Atomic::new(0) } }

    /// Calls `f` with what's in `m`, as `m.lock(f)` does, until it gives
    /// `Some`, and gives back what's in that. After each `None` the thread
    /// sleeps, without `m`, until it's woken, and then `f` looks again: it
    /// may be called any number of times, so one that gives `None` should
    /// change nothing.
    export fn wait<T, R, F: FnMut(&mut T) -> Option<R> + Discard>(
        &self,
        m: &Mutex<T>,
        mut f: F,
    ) -> R with F::e {
        loop {
            // Before looking, so that a `wake` after the look isn't missed.
            let woken = self.woken.load();
            if let Some(r) = m.lock(|x| f(x)) {
                return r;
            }
            // At once: what's waited for is work, which may be long in
            // coming, and looking takes the time of those that make it.
            self.woken.sleep(woken, 0);
        }
    }

    /// Wakes one of the threads that wait here, if any does: for a change
    /// that one thread can use, whichever it is.
    export fn wake_one(&self) {
        let _ = self.woken.fetch_add(1);
        self.woken.wake_one();
    }

    /// Wakes all the threads that wait here: each looks again.
    export fn wake_all(&self) {
        let _ = self.woken.fetch_add(1);
        self.woken.wake_all();
    }
}

/// Says the thread is waiting for another, in a loop that looks again and
/// again until that one has done something: so the machine may run
/// another thread, or rest a moment, before it looks again. It changes
/// nothing, and does nothing else.
///
/// It keeps the thread busy, so it's for a wait that's soon over; for any
/// other, `Atomic<u32>`'s `wait` sleeps.
#[intrinsic]
export fn spin();
