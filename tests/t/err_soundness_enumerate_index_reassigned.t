// The iterator a `for` goes through, given another in its body: what it
// gives after is the other's, whose indices may pass `a`'s length, so the
// loop keeps nothing of what the first gave (lemma I5 of
// docs/82-item-invariants.md; step 117).
fn f(a: &[u8], b: &[u8]) -> u8 with {} {
    let mut n = 0;
    for (i, _x) in it: a.iter().enumerate() {
        it = b.iter().enumerate();
        n = a[i];
    }
    n
}

fn main() {
    let _ = f(&[1], &[1, 2, 3]);
}
// error: can't prove `i < self.len()` for argument `i` of `index`
