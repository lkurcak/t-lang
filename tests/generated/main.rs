//! The generated families, a module each, in two test binaries: this one
//! and `tests/generated_more.rs`, which has the other half, by how long
//! they take. Cargo runs test binaries one after another but a binary's
//! tests side by side, and most families are a test or two, each checking
//! its programs one after another: each family a binary of its own kept
//! all but a core or two idle while it ran. Here every family's tests run
//! at once. Two binaries, as CI gives each a job of its own, and a pull
//! request waits for the longest job: all the families in one took 19
//! minutes there, eight more than any other job (retrospective 27).
//!
//! `cargo test --test generated semantics::` runs one family of these,
//! `cargo test --test generated_more captures::` one of the others.

mod assoc_unless;
mod cond_effects;
mod contracts;
mod contradictions;
mod copies;
mod counting;
mod counts_inferred;
mod enumerate_index;
mod exports;
mod field_where;
mod inclusive;
mod items;
mod joins;
mod learned;
mod lent_whole;
mod math;
mod open_bounds;
mod order;
mod origins;
mod reference_results;
mod semantics;
mod unless;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
