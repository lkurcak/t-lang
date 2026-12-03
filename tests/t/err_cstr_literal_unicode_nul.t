// Nor as `\u{0}`.
fn main() {
    let _s = c"\u{0}";
// error: a C string literal can't hold a 0
}
