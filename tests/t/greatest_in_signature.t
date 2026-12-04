// `least::<T>()` and `greatest::<T>()` of a type parameter in a
// signature (step 118), as in a loop's invariant before: what a call
// learns is of the type it's called at.
use core::num::{greatest, least};

fn room<T: Int>(x: T) -> { r: bool | r == (x < greatest::<T>()) } { x < greatest::<T>() }

fn floor<T: Int>() -> { r: T | r == least::<T>() } { least::<T>() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let x = 254u8;
    if room(x) {
        out.line(&(x + 1))?; // expect: 255
    }
    let y = 255u8;
    if !room(y) {
        out.line(&y)?; // expect: 255
    }
    let z: i8 = floor();
    out.line(&(z + 127))?; // expect: -1
    Ok(())
}
