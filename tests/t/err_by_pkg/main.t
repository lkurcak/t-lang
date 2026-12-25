// What a package's functions do after `by` is asked of it, not of who calls
// them (docs/139-by.md).
fn main() {
    by sums::wrong(3);
}
// error: what's after `by` must end, but it calls `never`, which doesn't say that it does
