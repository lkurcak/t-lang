// One of two iterators, after an `if`: its indices are less than one of
// their lengths, not `a`'s (step 117).
fn f(a: &[u8], b: &[u8], c: bool) -> u8 with {} {
    let mut n = 0;
    let mut e = a.iter().enumerate();
    if c {
        e = b.iter().enumerate();
    }
    for (i, _x) in e {
        n = a[i];
    }
    n
}

fn main() {
    let _ = f(&[1], &[1, 2, 3], true);
}
// error: can't prove `i < self.len()` for argument `i` of `index`
