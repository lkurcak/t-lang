// `core::gpu::ptx` is the PTX of the package that calls it, so it can only
// be called: through a value, no one would know whose.
fn main() {
    let f = core::gpu::ptx;
// error: `core::gpu::ptx` can only be called, not used as a value
    let _ = f();
}
