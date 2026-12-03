// A refined field of what a call gives a reference to, lent `&mut` to a
// call that says nothing of what it writes there: nothing proves the
// refinement again after the call, of a place the walk can't name, so the
// call must keep it, as its parameter's type doesn't (step 115).
#[derive(Discard, Copy)]
struct Q { x: u8 }

#[derive(Discard)]
struct P { a: { q: Q | q.x < 5 } }

fn get(p: &mut P) -> &mut P { p }
fn bad(x: &mut Q) {
    *x = Q { x: 9 };
}
fn need(v: { v: u8 | v < 5 }) -> u8 { v }

fn main() {
    let mut p = P { a: Q { x: 1 } };
    bad(&mut get(&mut p).a);
    let _ = need(p.a.x);
}
// error: can't prove `q.x < 5` of what `bad` may write behind argument `x`
