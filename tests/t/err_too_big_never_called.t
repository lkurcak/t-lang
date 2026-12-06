// A type of a function no copy of which is made is refused where it's
// written, as the program is checked.
#[allow(dead_code)]
fn never<T: Discard>(_x: T) -> usize {
    let a = [0u8; 3000000000];
    a.len()
}

fn main() {}
// error: values of `[u8; 3000000000]` would take 3000000000 bytes on a 32-bit machine
