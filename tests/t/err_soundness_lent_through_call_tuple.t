// A refined field of what a call gives a reference to, lent `&mut` to a
// call that says nothing of what it writes there: nothing proves the
// refinement again after the call, of a place the walk can't name, so the
// call must keep it, as its parameter's type doesn't (step 115).
#[derive(Discard)]
struct P { a: { q: (u8, u8) | q.0 < q.1 } }

fn get(p: &mut P) -> &mut P { p }
fn bad(x: &mut (u8, u8)) {
    *x = (9, 1);
}
fn need(a: u8, b: { b: u8 | a < b }) -> u8 { b }

fn main() {
    let mut p = P { a: (1, 2) };
    bad(&mut get(&mut p).a);
    let _ = need(p.a.0, p.a.1);
}
// error: can't prove `q.0 < q.1` of what `bad` may write behind argument `x`
