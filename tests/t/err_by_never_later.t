// That the call gives a `!` is known only from what comes after it, which
// stopped `t check` from 0.152.0 to 0.154.1.
fn give<T>(o: Option<T>) -> T {
    match o { Some(x) => x, None => panic("nothing") }
}
fn main() {
    let mut o = None;
    by give(o);
    o = Some(panic("something"));
}
// error: what's after `by` never gives anything back, so it proves nothing: code after it would never run, if it were run
