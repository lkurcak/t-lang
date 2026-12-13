// A lifetime no field mentions borrows all the same, as a `&'a ()` would:
// `At<'a>` holds an address of what it was made from, and its `get` reads
// it, which is sound only while `'a` lasts. Until 0.139.4 the lifetime was
// bivariant, so `a` outlived `x`, and safe code read what was gone.
use core::ffi::Ptr;

#[derive(Discard)]
struct At<'a> { at: Ptr<u32> }

impl<'a> At<'a> {
    fn of(x: &'a u32) -> At<'a> { At { at: Ptr::to(x) } }

    fn get(&self) -> u32 {
        // SAFETY: `'a` borrows what `at` is the address of.
        unsafe { self.at.read() }
    }
}

fn main() {
    let a = {
        let x = 5u32;
        At::of(&x)
    };
    // error: `x` doesn't live long enough
    let _n = a.get();
}
