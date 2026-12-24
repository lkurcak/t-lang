//! Runs out of stack, in the way its argument says (C5 of
//! docs/33-c-backend.md): `extern.rs` builds it and sees what it says. Each
//! way starts by writing `before`, which must be there to see at the end.

use alloc::boxed::Box;
use core::sync::Atomic;
use core::volatile::Volatile;
use std::io::{Error, Stdout};

/// Calls itself till the stack's gone, a few bytes a call.
fn small(n: u64) -> u64 with {} {
    let r = small(core::num::wrapping_add(n, 1));
    if r % 3 == 0 { r / 2 } else { r }
}

/// The same, each call with room for an array of 3 MiB that nothing writes
/// in on the way down: three of them end past 8 MiB of stack and 1 MiB of
/// guard, so only touching each page on the way finds the guard.
fn wide(n: u64) -> u64 with {} {
    if n == 0 {
        let a = three_mib(n);
        a[(n % 393216) as usize]
    } else {
        let r = wide(core::num::wrapping_sub(n, 1));
        if r % 3 == 0 { r / 2 } else { r }
    }
}

fn three_mib(n: u64) -> [u64; 393216] with {} {
    let r = wide(n);
    [r; 393216]
}

/// The same, with 64 KiB, and then `shift` calls of `small`'s size first,
/// so that where each array ends is another place.
fn shifted(shift: u64, n: u64) -> u64 with {} {
    let r = if shift == 0 { some(n) } else { shifted(shift - 1, n) };
    if r % 3 == 0 { r / 2 } else { r }
}

fn some(n: u64) -> u64 with {} {
    if n == 0 {
        let a = sixty_four_kib(n);
        a[(n % 8192) as usize]
    } else {
        let r = some(core::num::wrapping_sub(n, 1));
        if r % 3 == 0 { r / 2 } else { r }
    }
}

fn sixty_four_kib(n: u64) -> [u64; 8192] with {} {
    let r = some(n);
    [r; 8192]
}

/// Writes a line a call, so that the stack may run out in the C library.
fn writes(out: &mut Stdout, n: u64) -> u64 with panic {
    out.line(&n).unwrap();
    let r = writes(out, n + 1);
    if r % 3 == 0 { r / 2 } else { r }
}

/// A list whose drop calls itself, once a value.
#[derive(Discard)]
enum Chain { End, Link(u64, Box<Chain>) }

fn main(os: std::Os) -> Result<(), Error> with {alloc, panic} {
    let mut out = os.stdout;
    let threads = os.threads;
    let shift = match os.args.get(1) {
        Some(s) => s.parse::<u64>().unwrap(),
        None => 0,
    };
    out.line(&"before")?;
    let r = match os.args.get(0).unwrap_or("") {
        "small" => small(0),
        "wide" => wide(1000),
        "writes" => writes(&mut out, 0),
        "small-thread" => threads.spawn(|| small(0)).join(),
        "wide-thread" => threads.spawn(|| wide(1000)).join(),
        // Beside one that never ends, whose stack is next to this one's.
        "shifted-thread" => {
            let started = Atomic::new(false);
            let a = threads.spawn(|| {
                while !started.load() {}
                shifted(shift, 1000)
            });
            let b = threads.spawn(|| {
                started.store(true);
                while started.load() {}
                0u64
            });
            a.join() / 2 + b.join()
        },
        "together" => {
            let a = threads.spawn(|| {
                let b = threads.spawn(|| small(1));
                small(2) / 2 + b.join() / 2
            });
            let b = threads.spawn(|| wide(1000));
            let c = threads.spawn(|| small(4));
            a.join() / 4 + b.join() / 4 + c.join() / 4
        },
        "dropped" => {
            let mut chain = Chain::End;
            for i in 0..1000000u64 {
                chain = Chain::Link(i, Box::new(chain));
            }
            0
        },
        // Not out of stack: nothing is at this address.
        "address" => {
            // SAFETY: none. It's `unsafe` code's mistake, made on purpose.
            let v: &Volatile<u64> = unsafe { Volatile::at(4096) };
            v.read()
        },
        _ => panic("no such way"),
    };
    out.line(&f"after {r}")
}
