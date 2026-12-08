fn a(r: &mut u8) -> u8 {
    let &x = r;
    x
}

fn main() {
    let mut n = 1u8;
    let _ = a(&mut n);
}
// error: this pattern matches a `&` reference, but the value is `&mut u8`: write `&mut` for its `&`
