#[derive(Discard)]
enum E { A(u8), B }

fn a(e: Option<&E>) -> u8 {
    match e {
        Some(&E::A(n)) => n,
        None => 0,
    }
}

fn main() {
    let _ = a(None);
    let _ = E::B;
}
// error: non-exhaustive `match`: `Option::Some(E::B)` not covered
