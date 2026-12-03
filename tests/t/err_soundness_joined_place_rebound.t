// A place one branch reads, `*q`, which the other changes what's above:
// it rebinds `q`. Where they meet, that branch's case of `*q` says only
// what's declared there after, through the `q` after: not what a read of
// `*q` at the start would have said, of the lists `q` pointed to then,
// whose elements are below 3 (`joined_place_read_once.t`; lemma J4 of
// docs/61-proof-search.md).
use alloc::list::List;

fn f(c0: bool, c: bool, x: u8) -> { r: u8 | r < 3 } with {alloc, panic} {
    let mut l1: List<{ v: u8 | v < 3 }> = List::new();
    l1.push(1);
    let mut l1b: List<{ v: u8 | v < 3 }> = List::new();
    l1b.push(2);
    let mut l2: List<u8> = List::new();
    l2.push(x);
    let mut q: &List<u8> = &l2;
    if c0 {
        q = &l1;
    } else {
        q = &l1b;
    }
    if c {
        q = &l2;
    } else {
        let _ = q.len();
    }
    if q.len() == 0 {
        return 0;
    }
    q[0]
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    out.line(&f(true, true, 200))
}
// error: can't prove `r < 3`
