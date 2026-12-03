// A kernel the program never calls is used all the same: the GPU calls it,
// through `core::gpu::ptx()`, so it isn't "never used".
#[kernel]
fn half(_: usize, o: &mut f32, a: &f32) with {} {
    *o = *a / 2.0;
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line("ok") // expect: ok
}
