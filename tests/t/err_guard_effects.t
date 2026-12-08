// What a guard does is what the function does.
fn g(o: Option<u8>) -> u8 with {} {
    match o {
        Some(x) if 10 / x > 1 => 1,
        _ => 0,
    }
}

fn main() {
    let _ = g(None);
}
// error: `/` may panic, but `g` doesn't say `with panic`
