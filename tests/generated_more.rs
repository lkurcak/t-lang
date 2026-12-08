//! The other half of the generated families: see `generated/main.rs`,
//! which has the first, and why there are two. Each is a file of
//! `tests/generated/`, as those are.

#[path = "generated/bounds.rs"]
mod bounds;
#[path = "generated/captures.rs"]
mod captures;
#[path = "generated/discard_when.rs"]
mod discard_when;
#[path = "generated/division.rs"]
mod division;
#[path = "generated/entry.rs"]
mod entry;
#[path = "generated/float_places.rs"]
mod float_places;
#[path = "generated/floats.rs"]
mod floats;
#[path = "generated/for_loops.rs"]
mod for_loops;
#[path = "generated/framed.rs"]
mod framed;
#[path = "generated/inherit.rs"]
mod inherit;
#[path = "generated/instantiation.rs"]
mod instantiation;
#[path = "generated/laws.rs"]
mod laws;
#[path = "generated/loans.rs"]
mod loans;
#[path = "generated/maps.rs"]
mod maps;
#[path = "generated/one_way.rs"]
mod one_way;
#[path = "generated/overflow.rs"]
mod overflow;
#[path = "generated/places.rs"]
mod places;
#[path = "generated/projection_eqs.rs"]
mod projection_eqs;
#[path = "generated/rebound.rs"]
mod rebound;
#[path = "generated/soundness.rs"]
mod soundness;
#[path = "generated/sources.rs"]
mod sources;
#[path = "generated/step_by.rs"]
mod step_by;
#[path = "generated/summaries.rs"]
mod summaries;
#[path = "generated/sums.rs"]
mod sums;
#[path = "generated/values.rs"]
mod values;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
