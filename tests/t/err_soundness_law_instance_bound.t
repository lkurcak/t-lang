// A law at one type of a generic impl is proved under the bounds of the
// law's trait's impl only: without `B: Small`, an `X<B, u8>` of another
// `B` can have any `n`, so the law isn't proved (docs/124-ranges-bounded.md).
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

impl<B: Discard> Capped for X<B, u8> {}

fn get<T: Capped>(t: &T) -> u8 with {} {
    let a = [1u8; 10];
    a[t.pick()]
}

fn main() {}
// error: can't prove `n < 10` for the result of `pick`
