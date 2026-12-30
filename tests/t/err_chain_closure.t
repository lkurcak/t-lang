// The same where a bound says what its items are.
fn main() {
    let _l = (0..3usize).chain(|| 1usize);
}
// error: `chain` needs its `J` to implement `Iterator`, and `{closure}` doesn't
