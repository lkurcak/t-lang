// `greatest::<T>()` of a type parameter in a signature (step 118) is proved
// of the body, as any refinement is.
use core::num::greatest;

fn top<T: Int>(x: T) -> { r: T | r == greatest::<T>() } { x }

fn main() {
    let _ = top(3u8);
}
// error: can't prove `r == greatest::<T>()` for the result of `top`
