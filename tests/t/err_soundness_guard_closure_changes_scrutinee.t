// Nor through a closure the guard calls.
fn f(mut o: Option<u8>) -> u8 {
    match o {
        None => 0,
        Some(x) if (|| {
            o = None;
            true
        })() => x,
        Some(x) => x,
    }
}

fn main() {
    let _ = f(Some(1));
}
// error: cannot borrow `o` as mutable while `o` is borrowed
