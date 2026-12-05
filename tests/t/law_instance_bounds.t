// A law at one type of a generic impl is proved under the bounds of the
// law's trait's impl: here `B: Small` is what makes `n` less than 10, so
// the law holds of every `X<B, u8>` the impl is for
// (docs/124-ranges-bounded.md).
trait Small {}

impl Small for u8 {}

trait Pick {
    fn pick(&self) -> usize;
}

trait Capped: Pick {
    law fn pick(&self) -> { n: usize | n < 10 };
}

#[derive(Discard)]
struct X<A, C> { a: A, c: C, n: { n: usize | n < 10 where A: Small } }

impl<A, C> X<A, C> {
    #[measure]
    fn n(&self) -> usize { self.n }
}

impl<A: Discard, C: Discard> Pick for X<A, C> {
    fn pick(&self) -> { n: usize | n == self.n() } { self.n }
}

impl<B: Small + Discard> Capped for X<B, u8> {}

fn get<T: Capped>(t: &T) -> u8 with {} {
    let a = [1u8; 10];
    a[t.pick()]
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    out.line(&get(&X { a: 1u8, c: 2u8, n: 3 }))?; // expect: 1
    Ok(())
}
