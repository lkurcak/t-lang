// A struct's field too big is said where the field is, though nothing
// uses the struct.
#[allow(dead_code)]
#[derive(Discard)]
struct Big { a: [u8; 3000000000] }

fn main() {}
// error: values of `[u8; 3000000000]` would take 3000000000 bytes on a 32-bit machine
