// Whatever its function may do is of what's run (docs/139-by.md, lemma B1).
fn halts(n: u64) with panic if n == 0 ends {
    if n == 0 { panic("none") }
}
fn both(n: u64) with panic {
    by halts(1);
    by halts(n);
}
fn main() {
    both(1);
}
// error: `halts` may panic, but what's after `by` isn't run, so it can have no effects
