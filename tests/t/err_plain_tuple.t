use core::mem::Plain;

fn f<T: Plain>() {}

fn main() {
    f::<(u8, u8)>();
    // error: `f` needs its `T` to implement `core::mem::Plain`, and `(u8, u8)` doesn't
}
