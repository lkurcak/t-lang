//! The generated families that take least: see `generated/main.rs`, and
//! why there are three binaries. CI runs this one in Ubuntu's test job, with
//! the binaries that take seconds, not in a job of its own. Each is a file
//! of `tests/generated/`, as those are.

#[path = "generated/assoc_unless.rs"]
mod assoc_unless;
#[path = "generated/bounds.rs"]
mod bounds;
#[path = "generated/cond_effects.rs"]
mod cond_effects;
#[path = "generated/contracts.rs"]
mod contracts;
#[path = "generated/contradictions.rs"]
mod contradictions;
#[path = "generated/copies.rs"]
mod copies;
#[path = "generated/counting.rs"]
mod counting;
#[path = "generated/discard_when.rs"]
mod discard_when;
#[path = "generated/division.rs"]
mod division;
#[path = "generated/entry.rs"]
mod entry;
#[path = "generated/exports.rs"]
mod exports;
#[path = "generated/field_where.rs"]
mod field_where;
#[path = "generated/float_places.rs"]
mod float_places;
#[path = "generated/for_loops.rs"]
mod for_loops;
#[path = "generated/framed.rs"]
mod framed;
#[path = "generated/inherit.rs"]
mod inherit;
#[path = "generated/instantiation.rs"]
mod instantiation;
#[path = "generated/joins.rs"]
mod joins;
#[path = "generated/learned.rs"]
mod learned;
#[path = "generated/lent_whole.rs"]
mod lent_whole;
#[path = "generated/loans.rs"]
mod loans;
#[path = "generated/one_way.rs"]
mod one_way;
#[path = "generated/order.rs"]
mod order;
#[path = "generated/origins.rs"]
mod origins;
#[path = "generated/overflow.rs"]
mod overflow;
#[path = "generated/projection_eqs.rs"]
mod projection_eqs;
#[path = "generated/reference_results.rs"]
mod reference_results;
#[path = "generated/soundness.rs"]
mod soundness;
#[path = "generated/sources.rs"]
mod sources;
#[path = "generated/summaries.rs"]
mod summaries;
#[path = "generated/sums.rs"]
mod sums;
#[path = "generated/unless.rs"]
mod unless;
#[path = "generated/values.rs"]
mod values;

/// Each thread here checks programs one after another, allocating all the
/// while: with the system's allocator they wait for each other.
#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;
