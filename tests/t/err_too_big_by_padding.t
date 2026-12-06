// C puts `b` at an offset that's a multiple of 8, after a byte of padding:
// its fields' sizes add up to the greatest `isize`, but the struct's don't.
#[allow(dead_code)]
#[derive(Discard)]
struct S { a: [u8; 2147483639], b: u64 }

fn main() {
    let _s: Option<&S> = Option::None;
}
// error: values of `S` would take 2147483648 bytes on a 32-bit machine
