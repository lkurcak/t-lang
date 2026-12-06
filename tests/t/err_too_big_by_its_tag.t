// An enum is a 4-byte tag and a union of its variants' fields: this one is
// 5 bytes too big, though its array alone fits.
fn main() {
    let _a: Option<[u8; 2147483647]> = Option::None;
}
// error: values of `Option<[u8; 2147483647]>` would take 2147483652 bytes on a 32-bit machine
