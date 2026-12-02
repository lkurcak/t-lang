// A map of values that must be used up isn't `Discard`: `free_with`
// uses it up.
use alloc::map::Map;

struct Ticket { seat: u32 }

fn count(m: Map<u32, Ticket>) -> usize with {} { m.len() }

fn main() {}
// error: `m` is never used up, and its type, `Map<u32, Ticket>`, isn't `Discard`
