// Nor a reference in a field of what a `&mut` points to: each reference
// what's matched is found through is held, `s` and `s.r` here (lemma G2 of
// docs/129-guards.md; retrospective 29).
#[derive(Discard)]
struct S<'a> { r: &'a Option<u8>, k: u8 }

fn f<'a>(s: &mut S<'a>, b: &'a Option<u8>) -> u8 {
    match *s.r {
        None => 0,
        Some(x) if {
            s.r = b;
            x > 3
        } => x,
        Some(y) => y + s.k,
    }
}

fn main() {
    let a = Some(1u8);
    let b = None;
    let mut s = S { r: &a, k: 0 };
    let _ = f(&mut s, &b);
}
// error: cannot assign to `s.r` while `s.r` is borrowed
