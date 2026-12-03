use core::mem::Plain;

#[derive(Copy, Discard)]
struct P { x: f32 }

fn f<T: Plain>() {}

fn main() {
    // T promises nothing of how a struct is laid out.
    f::<P>();
    // error: `f` needs its `T` to implement `core::mem::Plain`, and `P` doesn't
}
