// `as_bytes` only lends the bytes to be read: writing one could make them
// not UTF-8.
use alloc::string::String;

fn main() with alloc {
    let s = String::from("a");
    match s.as_bytes().get_mut(0) {
        Some(b) => *b = 0xFF,
        None => {},
    }
    let _v = s.as_str();
    s.discard();
}
// error: cannot borrow `*s.as_bytes()` as mutable: it's behind a `&` reference, `s.as_bytes()`, and only what's behind a `&mut` can be changed
