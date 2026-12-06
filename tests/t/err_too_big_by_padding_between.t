// A field starts where its alignment lets it: `b` at 8, after the byte
// of `a`, so `c` ends at 2147483647 and the struct, aligned to 8, at
// 2147483648. With no padding between, it would end at 2147483640.
#[allow(dead_code)]
#[derive(Discard)]
struct S { a: u8, b: u64, c: [u8; 2147483631] }

fn main() {}
// error: values of `S` would take 2147483648 bytes on a 32-bit machine
