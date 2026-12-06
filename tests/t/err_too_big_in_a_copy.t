// A type too big only at a copy's types is refused as the program is
// lowered, at the copy: `f::<u8>`'s array fits, `f::<u64>`'s doesn't.
fn f<T: Copy>(x: T) -> usize {
    let a = [x; 1000000000];
    a.len()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f(1u8))?;
    out.line(&f(1u64))
}
// error: values of `[u64; 1000000000]` would take 8000000000 bytes on a 32-bit machine
