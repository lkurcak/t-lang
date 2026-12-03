// The interpreter can't make the GPU's code: a C compiler does.
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line("before")?; // expect: before
    out.line(&core::gpu::ptx().text().to_bytes().len())
// error: `core::gpu::ptx` is the GPU's code, which the interpreter can't make
}
