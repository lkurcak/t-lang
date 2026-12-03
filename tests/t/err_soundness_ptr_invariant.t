// What's at an address may be written through it, so it's invariant, as a
// `&mut` is: a `Ptr<&'static u8>` isn't a `Ptr<&'a u8>`, or a short-lived
// reference could be written where a `'static` one is read.
use core::ffi::Ptr;

fn shorten<'a>(p: Ptr<&'static u8>) -> Ptr<&'a u8> {
    p
    // error: lifetime
}

fn main() {}
