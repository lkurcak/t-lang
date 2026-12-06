// Two fields that each fit don't together.
#[allow(dead_code)]
#[derive(Discard)]
struct Big { a: [u8; 2000000000], b: [u8; 2000000000] }

fn main() {
    let _b: Option<&Big> = Option::None;
}
// error: values of `Big` would take 4000000000 bytes on a 32-bit machine
