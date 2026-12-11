// An adapter's own `chain` can't run the iterator it's given: that needs
// what its `next` may do, `J::e`, which `Iterator`'s `chain` doesn't say. So
// it can't give the closure it holds a value of that iterator's, which the
// closure, walked knowing it's given what `0..8` gives, would index with
// (lemma J1 of docs/131-queues-and-chains.md).
// error: `next` may have the effects `J::e`, but `chain` doesn't say `with J::e`
mod m {
    #[derive(Discard where I: Discard, P: Discard)]
    pub struct Mine<I, P> { iter: I, p: P }

    pub fn mine<I: Iterator, P: FnMut(&I::Item)>(iter: I, p: P) -> Mine<I, P> { Mine { iter, p } }

    impl<I: Iterator, P: FnMut(&I::Item)> Iterator for Mine<I, P> where I::Item: Discard {
        type Item = I::Item;
        effect e = {I::e, P::e};

        fn next(&mut self) -> Option<I::Item> with {I::e, P::e} {
            match self.iter.next() {
                Some(x) => {
                    (self.p)(&x);
                    Some(x)
                },
                None => None,
            }
        }

        fn chain<J: Iterator<Item = I::Item>>(
            mut self,
            mut other: J,
        ) -> core::iter::Chain<Self, J> {
            loop {
                match other.next() {
                    Some(x) => (self.p)(&x),
                    None => {},
                }
            }
        }
    }
}

fn main() {
    let a: [u8; 8] = [0; 8];
    let it = m::mine(0..8, |x: &usize| {
        let v = a[*x];
        let _ = v;
    });
    let _c = it.chain(100..101);
}
