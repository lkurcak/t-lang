// What a `&mut` binds is a `&` in the guard: it can't be passed on as a
// `&mut`, which could change what's matched.
fn bump(x: &mut u8) -> bool {
    *x = *x + 1;
    true
}

fn f(o: &mut Option<u8>) -> u8 {
    match o {
        Some(x) if bump(x) => *x,
        _ => 0,
    }
}

fn main() {
    let mut o = Some(1u8);
    let _ = f(&mut o);
}
// error: expected `&mut u8`, found `&u8`
