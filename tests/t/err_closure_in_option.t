// Nor is an `Option` of one an iterator, by what impls there are, as in
// `err_closure_in_array.t`.
fn main() {
    let k = 1u8;
    let _l = (0..3u8).chain(Some(|| k));
}
// error: `chain` needs its `J` to implement `Iterator`, and `Option<{closure}>` doesn't
