//! A third of the generated families' time: see `generated/main.rs`, which
//! has `math` and why there are three binaries. Each is a file of
//! `tests/generated/`, as those are.

#![cfg(target_os = "linux")]

#[path = "generated/captures.rs"]
mod captures;
#[path = "generated/coerced.rs"]
mod coerced;
#[path = "shared/cores.rs"]
mod cores;
#[path = "generated/ends.rs"]
mod ends;
#[path = "generated/enumerate_index.rs"]
mod enumerate_index;
#[path = "generated/floats.rs"]
mod floats;
#[path = "generated/held_closures.rs"]
mod held_closures;
#[path = "generated/in_themselves.rs"]
mod in_themselves;
#[path = "generated/inclusive.rs"]
mod inclusive;
#[path = "generated/items.rs"]
mod items;
#[path = "shared/kept.rs"]
mod kept;
#[path = "generated/maps.rs"]
mod maps;
#[path = "generated/semantics.rs"]
mod semantics;
#[path = "generated/step_by.rs"]
mod step_by;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
