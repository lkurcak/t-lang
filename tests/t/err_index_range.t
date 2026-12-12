// `[..]` takes one index. A range there is a sub-slice in Rust, which is
// `slice`'s here: the message says so, not that a range isn't a `usize`.
fn mid(s: &[u8], a: usize, b: { b: usize | a <= b && b <= s.len() }) -> usize {
    let t = &s[a..b];
    t.len()
}

fn main() {
    let a: [u8; 3] = [1, 2, 3];
    let _ = mid(a.as_slice(), 1, 2);
}
// error: `[..]` takes one index, not a range: the values from one index up to another are `s.slice(a..b)`, a reference to them, so with no `&` before it
