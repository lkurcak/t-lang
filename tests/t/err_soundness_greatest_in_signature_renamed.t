// A trait's method says what it gives of its own type parameter's
// greatest (step 118). An impl that calls the parameter `U` doesn't get
// out of proving it, and its caller can't assume what wasn't proved.
use core::num::greatest;

trait Top {
    fn top<T: Int>(&self, x: T) -> { r: T | r == greatest::<T>() };
}

#[derive(Discard)]
struct A {}

impl Top for A {
    fn top<U: Int>(&self, x: U) -> U { x }
}

fn need(_x: { x: u8 | x == 255 }) {}

fn main() {
    let a = A {};
    need(a.top(3u8));
}
// error: can't prove `x == 255` for argument `_x` of `need`
// error: can't prove `r == greatest::<T>()` for the result of `top`
