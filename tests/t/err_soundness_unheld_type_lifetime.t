// A type parameter no field mentions is held all the same, as a `T` field
// would be, so `Of<T>` is covariant in it: an `Of<&'a u32>` isn't an
// `Of<&'static u32>`. Until 0.139.4 it was bivariant, and it was.
use core::ffi::Ptr;

#[derive(Discard)]
struct Of<T> { at: Ptr<u8> }

fn longer<'a>(o: Of<&'a u32>) -> Of<&'static u32> {
    o
    // error: lifetime may not live long enough: this needs `'a` to outlive `'static`
}

fn main() {}
