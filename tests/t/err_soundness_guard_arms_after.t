// The arms after a guard's know only that it didn't hold, or that its
// pattern didn't match: here `i` may be anything.
fn f(a: [u8; 4], o: Option<usize>) -> u8 with {} {
    match o {
        Some(i) if i < 4 => a[i],
        Some(i) => a[i],
        None => 0,
    }
}

fn main() {
    let _ = f([1, 2, 3, 4], None);
}
// error: can't prove `i < self.len()` for argument `i` of `index`
