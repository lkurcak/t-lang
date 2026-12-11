// A closure kept in a program's own sealed adapter is walked knowing it's
// given what `0..8` gives; chaining another iterator after the adapter
// changes nothing it's given, as the adapter's methods can't run the other
// iterator (lemma J1 of docs/131-queues-and-chains.md). So `a[*x]` needs no
// check, and the values after it are `100`.
use alloc::list::List;

mod m {
    #[derive(Discard where I: Discard, P: Discard)]
    pub struct Seen<I, P> { iter: I, p: P }

    /// `iter`'s values, each shown to `p` as it's given.
    pub fn seen<I: Iterator, P: FnMut(&I::Item)>(iter: I, p: P) -> Seen<I, P> { Seen { iter, p } }

    impl<I: Iterator, P: FnMut(&I::Item)> Iterator for Seen<I, P> where I::Item: Discard {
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
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let a: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
    let mut sum: u32 = 0;
    let all: List<usize> = m::seen(0..8, |x: &usize| sum = sum + a[*x] as u32).chain(
        100..102,
    ).collect();
    out.line(&all.len())?; // expect: 10
    out.line(&sum)?;       // expect: 36
    Ok(())
}
