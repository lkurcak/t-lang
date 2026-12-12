// As `err_range_literal_infer.t`, of a range with its end.
fn main() {
    let mut n: u8 = 0;
    for _press in 0..=3 {
        n = 1;
    }
    let _ = n;
}
// error: cannot infer the type of this range's ends; nothing here says what it is, so write it after one of them, as in `0usize..=3`
