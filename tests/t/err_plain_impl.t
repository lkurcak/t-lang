use core::mem::Plain;

#[derive(Copy, Discard)]
struct P { x: f32 }

impl Plain for P {}
// error: `core::mem::Plain` is built in: only the integer and float types, and arrays of them, implement it

fn main() {}
