// A guard can't point the reference a `match` finds what it matches through
// at another value: the arm binds from the place once the guard holds, so
// `x` would be read as an `E::P`'s reference from an `E::Q`'s number, and
// `*x` would read address 4096; and the arms after would be tried on a value
// the last run has no arm for (lemma G2 of docs/129-guards.md). Accepted by
// 0.137.0 and 0.138.0 (retrospective 29).
#[derive(Copy, Discard)]
enum E<'a> { P(&'a u64), Q(usize) }

fn f<'a>(a: &E<'a>, b: &E<'a>) -> u64 {
    let mut r = a;
    match *r {
        E::Q(_) => 0,
        E::P(x) if {
            r = b;
            true
        } => *x,
        E::P(_) => 1,
    }
}

fn main() {
    let v = 7u64;
    let _ = f(&E::P(&v), &E::Q(4096));
}
// error: cannot assign to `r` while `r` is borrowed
