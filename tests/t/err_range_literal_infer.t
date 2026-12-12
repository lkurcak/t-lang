// A range of literals that nothing gives a type has none: the message
// says to write one on an end, as a range's type has no text to write it
// in (t-aoc26's fifth day).
fn main() {
    let mut n: u8 = 0;
    for _press in 0..3 {
        n = 1;
    }
    let _ = n;
}
// error: cannot infer the type of this range's ends; nothing here says what it is, so write it after one of them, as in `0usize..3`
