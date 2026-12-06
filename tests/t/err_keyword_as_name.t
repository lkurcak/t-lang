// Rust's keywords are reserved: the message says so where one is used as a
// name. T's own are names (`keywords_as_names.t`).
fn main() {
    let type = 1u8;
    let _ = type;
}
// error: `type` is a keyword, so it can't be a name
