//! A product added to something, in `f32` and `f64`, rounded twice, as T
//! says: no `fma`, which clang would make of it but for
//! `-ffp-contract=off` (lemma K4 of docs/114-kernels.md).
// module main: unfused
// fma: none

#[kernel]
fn unfused(_: usize, o: &mut f32, a: &f32, b: f32, c: f64) with {} {
    let x = *a * b + 1.5;
    let y = (*a as f64) * c - c;
    *o = x * x + f32::nearest_f64(y * c + c);
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line("== main")?;
    if let Some(text) = core::gpu::ptx().text().to_str() {
        out.line(text)?;
    }
    Ok(())
}
