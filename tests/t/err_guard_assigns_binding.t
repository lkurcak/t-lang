// Nor assign it, `mut` or not.
fn f(o: Option<u8>) -> u8 {
    match o {
        Some(mut x) if {
            x = 9;
            true
        } => x,
        Some(_) => 1,
        None => 0,
    }
}

fn main() {
    let _ = f(Some(1));
}
// error: cannot assign to `x` in its arm's guard: what the pattern binds is only read there, as it's bound once the guard holds
