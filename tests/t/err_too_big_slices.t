// A reference to a slice is an address and a `uint64_t` length, 16 bytes
// on a 32-bit machine too: 2^27 of them are 2^31 bytes.
fn main() {
    let _a: Option<&[&[u8]; 134217728]> = Option::None;
}
// error: values of `[&[u8]; 134217728]` would take 2147483648 bytes on a 32-bit machine
