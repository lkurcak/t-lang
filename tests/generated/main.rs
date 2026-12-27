//! The generated families, a module each, in three test binaries: this
//! one, which has `math` and little else, `tests/generated_more.rs` and
//! `tests/generated_rest.rs`, each about a third of their time, and each a
//! job of CI's. Cargo runs test binaries one after another but a binary's
//! tests side by side, and most families are a test or two, each checking
//! its programs one after another: each family a binary of its own kept all
//! but a core or two idle while it ran. Several binaries, as CI gives each a
//! job, and a pull request waits for the longest job: all the families in
//! one took 19 minutes there, eight more than any other job (retrospective
//! 27). `math`'s `f64` test runs its functions on threads of its own, and
//! took 11 minutes of CI's four cores, so it had a binary to itself
//! (retrospective 30); since #283 it takes about 100 seconds.
//!
//! On 21 Dec 2026, each binary whole on four cores here, with what the C
//! compiler made kept: this one, `math` alone, 361 core-seconds in 92 s;
//! `generated_more` 324 in 85; `generated_rest` 342 in 86. With `math`,
//! `floats`, `laws`, `places` and `rebound` here, this one took 136 s and
//! the others 92 and 83, and CI's job for it was the longest on two of its
//! three runs. A family's share is what its tests take of every core side
//! by side, not one test's time alone: `math`'s took 134 s alone on CI's
//! runner and the four beside it 124, but on every core, 361 core-seconds
//! here to their 120. A new family goes in the binary whose job
//! `scripts/ci_times.py` says takes least; CI's log of a job has when each
//! test finished (`gh run view --job ID --log`).
//!
//! `cargo test --test generated math::` runs `math`, `cargo test --test
//! generated_more captures::` one of the others.

//!
//! What the families find is the same on every platform, so Linux alone
//! runs them: elsewhere each of the three binaries is empty, as the test
//! jobs of Windows and macOS build every test binary and run each.

#![cfg(target_os = "linux")]

#[path = "../shared/cores.rs"]
mod cores;
mod holders;
#[path = "../shared/kept.rs"]
mod kept;
mod math;
mod meant;
mod slice_patterns;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
