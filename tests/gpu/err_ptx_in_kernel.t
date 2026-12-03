//! A kernel can't use the PTX it's part of.
// build error: a kernel can't use `core::gpu::ptx`

fn length() -> usize with {} { core::gpu::ptx().text().to_bytes().len() }

#[kernel]
fn k(_: usize, o: &mut usize) with {} {
    *o = length();
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&core::gpu::ptx().text().to_bytes().len())
}
