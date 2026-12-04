// `a..=b` gives `b` too (step 118): `x < b` isn't known.
fn need(_x: { x: u8 | x < 9 }) {}

fn main() {
    for x in 3u8..=9 {
        need(x);
    }
}
// error: can't prove `x < 9`
