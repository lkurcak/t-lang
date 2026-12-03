// Nor written as `\x00`.
fn main() {
    let _s = c"a\x00b";
// error: a C string literal can't hold a 0
}
