//! The generated families, a module each, in three test binaries: this
//! one, which has `math` alone, `tests/generated_more.rs`, which has those
//! that take longest of the rest, and `tests/generated_short.rs`, which has
//! those that take least. Cargo runs test binaries one after another but a
//! binary's tests side by side, and most families are a test or two, each
//! checking its programs one after another: each family a binary of its own
//! kept all but a core or two idle while it ran. Several binaries, as CI
//! gives the first two a job each, and a pull request waits for the longest
//! job: all the families in one took 19 minutes there, eight more than any
//! other job (retrospective 27). `math`'s `f64` test runs its functions on
//! threads of its own and took 11 minutes of CI's four cores, the other
//! families 6.5 beside it, so it has a binary to itself (retrospective 30):
//! CI's log of a job has when each test finished (`gh run view --job ID
//! --log`). The rest took 6 to 7.3 minutes of their job on CI, the longest
//! but `math`'s, while Ubuntu's test job, which runs every binary not in a
//! job of its own, took 4.6: so `generated_short` runs there, with about a
//! third of their time.
//!
//! `cargo test --test generated math::` runs `math`, `cargo test --test
//! generated_more captures::` one of the others.

mod math;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
