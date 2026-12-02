// A variant whose field is refined isn't a value: a call through one
// wouldn't check the field, as a function with a refined parameter isn't.
#[derive(Copy, Discard)]
enum Small { It({ v: u8 | v < 3 }), No }

fn main() with {} {
    let _ = Some(2u8).map(Small::It);
}
// error: `Small::It` can't be used as a value: its field 0 has a refinement, which a call through a value wouldn't check
