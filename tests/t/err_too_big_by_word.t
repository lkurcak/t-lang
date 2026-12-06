// A `usize` is 4 bytes on a 32-bit machine: 2^29 of them are 2^31 bytes,
// one more than the greatest `isize` there.
fn main() {
    let _a: Option<&[usize; 536870912]> = Option::None;
}
// error: values of `[usize; 536870912]` would take 2147483648 bytes on a 32-bit machine
