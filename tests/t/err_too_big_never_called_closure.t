// The same of a closure's body, in a function no copy of which is made:
// of a type it names and makes nothing of, which no declaration says.
#[allow(dead_code)]
fn never<T: Discard>(_x: T) -> usize {
    let c = || core::mem::size_of::<[u8; 3000000000]>();
    c()
}

fn main() {}
// error: values of `[u8; 3000000000]` would take 3000000000 bytes on a 32-bit machine
