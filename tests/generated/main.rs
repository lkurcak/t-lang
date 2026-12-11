//! The generated families, a module each, in two test binaries: this one,
//! which has `math` alone, and `tests/generated_more.rs`, which has the
//! rest. Cargo runs test binaries one after another but a binary's tests
//! side by side, and most families are a test or two, each checking its
//! programs one after another: each family a binary of its own kept all but
//! a core or two idle while it ran. Two binaries, as CI gives each a job of
//! its own, and a pull request waits for the longest job: all the families
//! in one took 19 minutes there, eight more than any other job
//! (retrospective 27). `math`'s `f64` test runs its functions on threads of
//! its own and took 11 minutes of CI's four cores, the other families 6.5
//! beside it, so it has a binary to itself (retrospective 30): CI's log of
//! a job has when each test finished (`gh run view --job ID --log`).
//!
//! `cargo test --test generated math::` runs `math`, `cargo test --test
//! generated_more captures::` one of the others.

mod math;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
