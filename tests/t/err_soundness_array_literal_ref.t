// An array made here of references to refined places, taken apart by a
// pattern: each element is a reference that says what's declared behind
// it, the place's refinement, through an `Option` too.
#[derive(Discard)]
struct S { a: { v: u8 | v < 3 } }

fn main() with {} {
    let mut s = S { a: 1 };
    let arr = [Some(&mut s.a)];
    let [o] = arr;
    if let Some(r) = o {
        *r = 99;
    }
    let _ = s;
}
// error: can't prove `v < 3` for what's written through `*r`
