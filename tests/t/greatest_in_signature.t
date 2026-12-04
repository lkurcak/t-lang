// `least::<T>()` and `greatest::<T>()` of a type parameter in a
// signature (step 118), as in a loop's invariant before: what a call
// learns is of the type it's called at.
use core::num::{greatest, least};

fn room<T: Int>(x: T) -> { r: bool | r == (x < greatest::<T>()) } { x < greatest::<T>() }

fn floor<T: Int>() -> { r: T | r == least::<T>() } { least::<T>() }

// Of an alias, which names a type as any other, in an `ensures` too.
type Byte = u8;

fn top(x: { x: u8 | x < greatest::<Byte>() }) -> u8 ensures x + 1 <= greatest::<Byte>() { x }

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
    let w = top(9);
    out.line(&(w + 1))?; // expect: 10
    Ok(())
}
