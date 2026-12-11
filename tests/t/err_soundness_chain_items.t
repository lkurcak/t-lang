// What a chain gives isn't taken to be what its first iterator gives: `5`
// is no index of a list of 4 (docs/131-queues-and-chains.md, "What it
// doesn't do").
// error: can't prove `i < self.len()` for argument `i` of `index`
fn main() {
    let a: [u8; 4] = [0; 4];
    for r in (0..3usize).chain(5..8) {
        let _ = a[r];
    }
}
