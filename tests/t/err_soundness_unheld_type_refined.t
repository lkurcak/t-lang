// What's known of the values of a type parameter no field mentions is what's
// said of them, as of what's in an `Unsafe`: an `Of<usize>` of an address of
// 7 isn't an `Of<{ y: usize | y < 3 }>`. Until 0.139.4 a struct that held
// no `T` had no values of it to the walk, which any refinement is true of,
// and the index below was proved.
use core::ffi::Ptr;

#[derive(Discard)]
struct Of<T> { at: Ptr<u8> }

impl<T: Copy> Of<T> {
    fn of(x: &T) -> Of<T> { Of { at: Ptr::to(x).cast::<u8>() } }

    fn get(&self) -> T {
        // SAFETY: `at` is the address of a `T`.
        unsafe { self.at.cast::<T>().read() }
    }
}

fn main() {
    let x = 7usize;
    let o: Of<usize> = Of::of(&x);
    let p: Of<{ y: usize | y < 3 }> = o;
    // error: can't prove `y < 3` for `p`
    let a = [10u8, 11, 12];
    let _b = a[p.get()];
}
