// A step the caller knows nothing of may be 0: it says it isn't, or
// checks (docs/128-step-by.md).
fn every(s: &[u8], k: usize) -> u8 {
    let mut m = 0;
    for i in (0..s.len()).step_by(k) {
        m = s[i];
    }
    m
}

fn main() {}
// error: can't prove `s > 0` for argument `step` of `step_by`
