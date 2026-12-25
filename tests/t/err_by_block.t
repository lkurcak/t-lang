fn at_most(_n: u32) with {} ends {}
fn main() {
    let mut n = 1;
    by at_most({
        n += 1;
        n
    });
}
// error: what's after `by` isn't run, so a call there can only be given values, places and other calls: work this out in a `let` before it
