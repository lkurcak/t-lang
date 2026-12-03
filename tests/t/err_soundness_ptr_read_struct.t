// A struct isn't laid out as C's is, or as anything: reading its first
// field through a `cast` address breaks the obligation.
use core::ffi::Ptr;

#[derive(Copy, Discard)]
struct Point { x: u32, y: u32 }

fn main() {
    let p = Point { x: 1, y: 2 };
    let q: Ptr<u32> = Ptr::to(&p).cast();
    // SAFETY: wrong: a `Point` is there.
    let _x = unsafe { q.read() };
    // error: unsafe code broke its obligation: `Ptr::read` of `u32`s, but it's an address of `Point`s
}
