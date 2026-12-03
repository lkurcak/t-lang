// A `CStr` is a struct, with a private field: compare its bytes.
fn main() {
    match 3u8 {
        c"x" => {}
// error: a C string literal can't be a pattern
        _ => {}
    }
}
