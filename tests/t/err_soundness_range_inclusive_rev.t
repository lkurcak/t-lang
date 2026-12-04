// `(0..=4).rev()` gives 4 first (step 118): it isn't an index of four.
fn last(a: &[u8; 4]) -> u8 with {} {
    let mut n = 0;
    for i in (0..=4).rev() {
        n = a[i];
    }
    n
}

fn main() {
    let _ = last(&[1, 2, 3, 4]);
}
// error: can't prove `i < self.len()` for argument `i` of `index`
