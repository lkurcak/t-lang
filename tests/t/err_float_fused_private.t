// Whether the machine has a fused multiply-add is core's alone to ask: no
// program may tell machines apart.
fn main() {
    let f = core::float::fused();
    // error: `fused` isn't exported by `core`
}
