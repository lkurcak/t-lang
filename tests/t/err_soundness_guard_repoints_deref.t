// Nor the reference a reference points to, nor what it's in: here `*rr`,
// which the `match` reads `**rr` through (lemma G2 of docs/129-guards.md;
// retrospective 29).
fn f<'a>(rr: &mut &'a Option<u8>, b: &'a Option<u8>) -> u8 {
    match **rr {
        None => 0,
        Some(x) if {
            *rr = b;
            x > 3
        } => x,
        Some(y) => y,
    }
}

fn main() {
    let a = Some(1u8);
    let b = None;
    let mut r = &a;
    let _ = f(&mut r, &b);
}
// error: cannot assign to `*rr` while `*rr` is borrowed
