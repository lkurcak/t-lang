#[derive(Discard)]
struct P { a: u8, b: u8 }

fn get(p: &mut P) -> &mut P { p }
fn one(x: { x: u8 | x == 1 }) -> u8 { x }

fn main() {
    let mut p = P { a: 1, b: 2 };
    get(&mut p).a = 9;
    let _ = one(p.a);
}
// error: can't prove `x == 1` for argument `x` of `one`
