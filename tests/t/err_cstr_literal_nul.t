// C's string ends at its first 0, which T puts after a literal's text:
// one in it would cut it short.
fn main() {
    let _s = c"a\0b";
// error: a C string literal can't hold a 0
}
