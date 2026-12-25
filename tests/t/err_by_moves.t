#[derive(Discard)]
struct Pile { n: u32 }
fn eat(_p: Pile) with {} ends {}
fn main() {
    let q = (Pile { n: 1 }, 2u8);
    by eat(Pile { n: 1 });
    by eat(q.0);
}
// error: what's after `by` isn't run, so it can't use up `q.0`, a `Pile`, which isn't `Copy`: lend it, `&q.0`
