//! Nobody else's.

/// Where two `Side`s meet.
#[derive(Copy, Discard)]
export struct Corner { export at: u8 }

/// How many `corners` there are: a `Corner` each.
export fn corners() -> usize { 4 }
