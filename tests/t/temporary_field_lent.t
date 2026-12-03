// A refined field of what a call gives, or of a temporary, lent `&mut`
// to a call whose parameter says the refinement: the call keeps it, as
// its type says, so it's what's declared there after (step 115).
#[derive(Discard)]
struct P { a: { v: u8 | v < 5 } }

struct S { f: { t: usize | t < 5 } }

impl Discard for S {
    fn discard(self) {
        let a: [u8; 5] = [0, 1, 2, 3, 4];
        let _ = a[self.f];
    }
}

fn mk() -> S { S { f: 1 } }

fn get(p: &mut P) -> &mut P { p }

fn set(x: &mut { v: u8 | v < 5 }, v: { v: u8 | v < 5 }) {
    *x = v;
}

fn put(x: &mut { t: usize | t < 5 }) {
    *x = 4;
}

fn need(v: { v: u8 | v < 5 }) -> u8 { v }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut p = P { a: 1 };
    set(&mut get(&mut p).a, 3);
    out.line(&need(p.a))?; // expect: 3
    put(&mut mk().f);
    Ok(())
}
