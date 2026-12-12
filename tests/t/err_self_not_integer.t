// `greatest::<Self>()` in the refinement of an impl's method is of the
// impl's type, which must be an integer type: here it's a struct.
#[derive(Discard)]
struct W {
    v: u8,
}

impl W {
    fn top(&self) -> { x: u8 | x <= core::num::greatest::<Self>() } {
        self.v
    }
}

fn main() {}
// error: `W` isn't an integer type, which `core::num::greatest` is of
