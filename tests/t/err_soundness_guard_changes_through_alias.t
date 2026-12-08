// Nor through a `&mut` made before the `match`.
fn f(mut o: Option<u8>) -> u8 {
    let r = &mut o;
    match o {
        Some(x) if {
            *r = None;
            true
        } => x,
        _ => 0,
    }
}

fn main() {
    let _ = f(Some(1));
}
// error: cannot borrow `o` while `o` is mutably borrowed
