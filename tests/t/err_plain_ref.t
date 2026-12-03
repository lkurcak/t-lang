use core::mem::Plain;

fn f<T: Plain>() {}

fn main() {
    // C could make up an address.
    f::<&'static u8>();
    // error: `f` needs its `T` to implement `core::mem::Plain`, and `&'static u8` doesn't
}
