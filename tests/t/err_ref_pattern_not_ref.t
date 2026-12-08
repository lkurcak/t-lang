fn a() -> u8 {
    let &x = 5u8;
    x
}

fn main() {
    let _ = a();
}
// error: this pattern matches a `&` reference, but the value is `u8`
