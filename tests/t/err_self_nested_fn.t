// `Self` is the impl's type in the impl's methods, not in a function
// nested in one, which is a function of its own.
#[derive(Discard)]
struct W {
    v: u8,
}

impl W {
    fn f(&self) -> u8 {
        fn inner() -> u8 {
            let w: Self = W { v: 1 };
            w.v
        }
        inner() + self.v
    }
}

fn main() {}
// error: `Self` is a type only in a trait or an impl, and in their methods: here, write the type
