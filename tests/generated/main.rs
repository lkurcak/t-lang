//! The generated families, a module each, in three test binaries: this
//! one, which has `math` and four others, `tests/generated_more.rs` and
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
//! On 20 Dec 2026, each test alone on CI's runner, one at a time: `math`'s
//! two 134 seconds, the families here 124, `generated_more`'s 264 and
//! `generated_rest`'s 243, about half that side by side on its four cores.
//! A new family goes in the binary whose job `scripts/ci_times.py` says
//! takes least. CI's log of a job has when each test finished (`gh run view
//! --job ID --log`).
//!
//! `cargo test --test generated math::` runs `math`, `cargo test --test
//! generated_more captures::` one of the others.

mod floats;
mod laws;
mod math;
mod places;
mod rebound;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
