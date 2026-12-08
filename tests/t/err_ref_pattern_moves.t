use alloc::string::String;

// What a `&` pattern binds is copied out from behind the reference.
fn a(r: &String) -> usize {
    let &s = r;
    s.len()
}

fn main() {
    let s = String::from("a");
    let _ = a(&s);
}
// error: cannot move out of `*r`, which is behind a reference: a `String` isn't `Copy`, and the reference doesn't own it
