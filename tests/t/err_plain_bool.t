use core::mem::Plain;

fn f<T: Plain>() {}

fn main() {
    // C could write a 2, which no `bool` is.
    f::<bool>();
    // error: `f` needs its `T` to implement `core::mem::Plain`, and `bool` doesn't
}
