#[derive(Discard)]
struct P { a: { a: u8 | a < 3 } }

fn get(p: &mut P) -> &mut P { p }

fn main() {
    let mut p = P { a: 1 };
    get(&mut p).a = 5;
}
// error: can't prove `a < 3` for what's written to `get(&mut p).a`
