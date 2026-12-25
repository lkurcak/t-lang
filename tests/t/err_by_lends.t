// What isn't run changes nothing: `p` is still 1 after it, whatever `grow`
// ensures (docs/139-by.md, lemma B2).
#[derive(Discard)]
struct Pile { n: u32 }
fn grow(p: &mut Pile) with {} ends ensures p.n == 7 {
    p.n = 7;
}
fn main() {
    let mut p = Pile { n: 1 };
    by grow(&mut p);
}
// error: what's after `by` isn't run, so it can't change `p`, which is lent `&mut` here
