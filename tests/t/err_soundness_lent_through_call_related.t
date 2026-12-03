// A field whose refinement is about another field too, of what a call
// gives a reference to, lent `&mut` to a call: what the call writes there
// would have to be proved again with the other field, of a struct the
// walk can't name. So it's refused, as `&mut r.hi` is outside a call.
#[derive(Discard)]
struct R { lo: u8, hi: { h: u8 | h >= lo } }

fn get(r: &mut R) -> &mut R { r }

fn set(x: &mut u8, v: u8) {
    *x = v;
}

fn main() {
    let mut r = R { lo: 5, hi: 6 };
    set(&mut get(&mut r).hi, 0);
}
// error: can't borrow `get(&mut r).hi` as `&mut`
