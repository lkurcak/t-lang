// A type only named, as `size_of`'s, is refused too: on a 32-bit machine
// its size isn't a `usize`.
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&core::mem::size_of::<[u64; 1000000000]>())
}
// error: values of `[u64; 1000000000]` would take 8000000000 bytes on a 32-bit machine
