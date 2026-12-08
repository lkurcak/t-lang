// Nor change what a `&mut` it binds points to: in the guard it's a `&`.
fn f(o: &mut Option<u8>) -> u8 {
    match o {
        Some(x) if {
            *x = 9;
            true
        } => *x,
        Some(_) => 1,
        None => 0,
    }
}

fn main() {
    let mut o = Some(1u8);
    let _ = f(&mut o);
}
// error: cannot assign to `*x` in its arm's guard: what the pattern binds is only read there, as it's bound once the guard holds
