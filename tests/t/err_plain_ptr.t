use core::ffi::Ptr;
use core::mem::Plain;

fn f<T: Plain>() {}

fn main() {
    f::<Ptr<u8>>();
    // error: `f` needs its `T` to implement `core::mem::Plain`, and `Ptr<u8>` doesn't
}
