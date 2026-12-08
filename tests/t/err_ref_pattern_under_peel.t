// A `&` matches a reference in the value's type, never one the pattern
// looks through to get to it.
fn a(o: &Option<u8>) -> u8 {
    match o {
        Some(&x) => x,
        None => 0,
    }
}

fn main() {
    let _ = a(&None);
}
// error: this pattern matches a `&` reference, but the value is `u8`: the pattern looks through a reference already, to get to it, so what it binds there is a reference; leave out the `&`
