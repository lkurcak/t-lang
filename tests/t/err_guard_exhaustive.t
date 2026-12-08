// An arm with a guard covers nothing (lemma G3 of docs/129-guards.md).
fn f(o: Option<u8>) -> u8 {
    match o {
        Some(x) if x > 3 => x,
        Some(x) if x <= 3 => 0,
        None => 0,
    }
}

fn main() {
    let _ = f(None);
}
// error: non-exhaustive `match`: `Option::Some(_)` not covered, as an arm with a guard covers nothing: whether it matches is up to its guard; make the last of them an arm without one
