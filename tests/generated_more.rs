//! The generated families that take longest but `math`: see
//! `generated/main.rs`, which has `math`, and why there are three binaries.
//! Each is a file of `tests/generated/`, as those are.

#[path = "generated/captures.rs"]
mod captures;
#[path = "generated/counts_inferred.rs"]
mod counts_inferred;
#[path = "generated/enumerate_index.rs"]
mod enumerate_index;
#[path = "generated/floats.rs"]
mod floats;
#[path = "generated/inclusive.rs"]
mod inclusive;
#[path = "generated/items.rs"]
mod items;
#[path = "generated/laws.rs"]
mod laws;
#[path = "generated/maps.rs"]
mod maps;
#[path = "generated/open_bounds.rs"]
mod open_bounds;
#[path = "generated/places.rs"]
mod places;
#[path = "generated/rebound.rs"]
mod rebound;
#[path = "generated/semantics.rs"]
mod semantics;
#[path = "generated/step_by.rs"]
mod step_by;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
