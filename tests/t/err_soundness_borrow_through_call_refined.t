#[derive(Discard)]
struct P { a: { a: u8 | a < 3 } }

fn get(p: &mut P) -> &mut P { p }

fn main() {
    let mut p = P { a: 1 };
    let r = &mut get(&mut p).a;
    *r = 5;
}
// error: can't prove `a < 3` for what's written through `*r`
