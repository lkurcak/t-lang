#[derive(Discard)]
struct P { a: u8 }

fn get(p: &P) -> &P { p }

fn main() {
    let mut p = P { a: 1 };
    get(&p).a = 2;
    p.a = 3;
}
// error: cannot assign to `get(&p).a`: it's behind a `&` reference, `get(&p)`
