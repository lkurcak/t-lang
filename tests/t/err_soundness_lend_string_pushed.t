// `&s`, used as a `&str`, lends `s`, which can't be pushed to until that's
// read: a push may move its bytes.
use alloc::string::String;

fn id(s: &str) -> &str { s }

fn main() with alloc {
    let mut s = String::from("a");
    let r = id(&s);
    s.push_str("bcdefgh");
    assert_eq(r, "a");
}
// error: cannot borrow `s` as mutable while `s` is borrowed
