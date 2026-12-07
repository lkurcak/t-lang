// A step of 0 would give the start forever: `step_by` takes one more than
// 0 (docs/128-step-by.md).
fn main() {
    for _x in (0u8..5).step_by(0) {}
}
// error: can't prove `s > 0` for argument `step` of `step_by`
