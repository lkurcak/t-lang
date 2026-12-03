#[derive(Copy, Discard, Plain)]
// error: can't derive `Plain`
struct P { x: f32 }

fn main() {}
