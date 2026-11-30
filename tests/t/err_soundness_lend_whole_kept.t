// A borrow that outlives the call, through its result: what's written
// through the result after the call is checked against what it says,
// which is what the call may leave there, so each value of that must
// have the place's refinement at the call.
fn keep<'a, T: Discard>(a: &'a mut T, v: T) -> &'a mut T {
    *a = v;
    a
}

#[derive(Copy, Discard)]
struct S { f: { v: u32 | v > 0 } }

fn main() {
    let mut s = S { f: 1 };
    let r = keep(&mut s.f, 0);
    let _ = *r;
    let _ = s;
}
// error: can't prove `v > 0` for argument `v` of `keep`
