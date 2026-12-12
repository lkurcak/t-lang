// `Self` in an impl's method is a type, whole: it takes no arguments.
#[derive(Discard)]
struct W {
    v: u8,
}

impl W {
    fn f(&self) -> u8 {
        let x: Self<u8> = W { v: 1 };
        x.v + self.v
    }
}

fn main() {}
// error: `Self` takes no type arguments
