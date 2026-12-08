// A guard can't change what its `match` matches: the arms after it would
// be tested against what it left, and the last run of them has no arm for
// `None`, which the first covers (lemma G2 of docs/129-guards.md).
fn f(mut o: Option<u8>) -> u8 {
    match o {
        None => 0,
        Some(x) if {
            o = None;
            x > 3
        } => x,
        Some(x) => x + 1,
    }
}

fn main() {
    let _ = f(Some(1));
}
// error: cannot assign to `o` while `o` is borrowed
