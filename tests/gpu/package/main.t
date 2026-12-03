//! A program's kernels, and a library's, each in its own PTX module.
// module main: twice
// module ops: scale, twice

#[kernel]
fn twice(i: usize, o: &mut f32, a: &[f32]) with {} {
    if i < a.len() {
        *o = a[i] * 2.0;
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line("== main")?;
    if let Some(text) = core::gpu::ptx().text().to_str() {
        out.line(text)?;
    }
    out.line("== ops")?;
    if let Some(text) = ops::ptx().text().to_str() {
        out.line(text)?;
    }
    Ok(())
}
