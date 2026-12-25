// A slice is no longer than memory, as nothing that long can be made: so what
// makes one is refused in what's never run too (docs/139-by.md, lemma B4).
fn huge<const N: usize>() with {} ends {
    let _a = [[0u64; N]; N];
}
fn main() {
    by huge::<4000000000>();
}
// error: more than its greatest `isize`
