// What a stride gives is before its end, not a step before it: the last
// of `(0..5).step_by(2)` is 4, and `s[i + 1]` is past a slice of 5
// (docs/128-step-by.md).
fn pairs(s: &[u8]) -> u8 with {} {
    let mut m = 0;
    for i in (0..s.len()).step_by(2) {
        m = s[i + 1];
    }
    m
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
