use core::mem::Plain;

fn f<T: Plain>() {}

fn main() {
    f::<char>();
    // error: `f` needs its `T` to implement `core::mem::Plain`, and `char` doesn't
}
