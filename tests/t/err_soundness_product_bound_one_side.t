// `e >= n` isn't `e == n`: what bounds `n`, here `n * n` being a length,
// says nothing of what's below `e` (lemma P1 of docs/128-step-by.md).
fn past(n: usize, e: { e: usize | e >= n }, _c: { c: &[f64] | c.len() == n * n }) -> usize with {} {
    let mut s = 0;
    for ii in 0..e {
        s = ii + 64;
    }
    s
}

fn main() {}
// error: `+` may panic, but `past` doesn't say `with panic`
