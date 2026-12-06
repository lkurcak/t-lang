// A type whose values would take more than the greatest `isize` of bytes
// on a 32-bit machine is refused, wherever it is, as no machine could hold
// one on every machine (lemma A7 of docs/22-arrays.md).
fn main() {
    let _a: Option<[u64; 1000000000]> = Option::None;
}
// error: values of `[u64; 1000000000]` would take 8000000000 bytes on a 32-bit machine, more than its greatest `isize`, 2147483647
