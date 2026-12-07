// A `StepBy` is only made by `step_by`: its fields are `core`'s, so its
// step is never 0.
fn main() {
    let s = core::ops::StepBy { start: 0u8, end: 5, step: 0 };
    for _x in s {}
}
// error: field `start` of `StepBy` is private to `core::ops`
