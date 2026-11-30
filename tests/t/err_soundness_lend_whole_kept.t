// A borrow that outlives the call, through its result: what's written
// through the result after the call is checked against what it says,
// which is what the call may leave there, so each value of that must
// have the place's refinement at the call. `keep`'s refinement gives it a
// signature the checker keeps, which says its parameter is lend-framed:
// not call-scoped, though what it ensures is learned as of one.
fn keep<'a, T: Discard>(a: &'a mut T, v: T, n: { n: u8 | n < 9 }) -> &'a mut T {
    let _ = n;
    *a = v;
    a
}

#[derive(Copy, Discard)]
struct S { f: { v: u32 | v > 0 } }

fn main() {
    let mut s = S { f: 1 };
    let r = keep(&mut s.f, 0, 1);
    let _ = *r;
    let _ = s;
}
// error: can't prove `v > 0` for argument `v` of `keep`
// error: can't prove `v > 0` for field `f` of `S`
