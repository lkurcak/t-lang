// What working out a const makes at a copy's types is refused before it's
// run.
fn f<T: Copy>(x: T) -> usize {
    let a = [x; 1000000];
    a.len()
}

const C: usize = f([0u8; 4000]);

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&C)
}
// error: values of `[[u8; 4000]; 1000000]` would take 4000000000 bytes on a 32-bit machine
