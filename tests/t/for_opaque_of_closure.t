// What `each` returns is made of a closure, and what calls of that do isn't
// known until `main`'s proofs are done; but it's an iterator whatever they
// do, by its bounds, so a `for` over it and its items are what they are.
fn each<F: Fn() + Discard>(f: F) -> impl Iterator<Item = u64> + Discard {
    (0..3u64).map(move |x| { f(); x })
}

fn below<F: Fn(u64) -> bool + Discard>(n: u64, f: F) -> impl Iterator<Item: Discard> + Discard {
    (0..n).filter(move |x| f(*x))
}

fn nop() {}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut n = 0u8;
    for _x in each(nop) { n = 1; }
    for _ in each(|| ()) { n = 2; }
    out.line(&n)?; // expect: 2
    for x in each(|| ()) { out.line(&x)?; }
    // expect: 0
    // expect: 1
    // expect: 2
    let k = 2u64;
    let mut even = below(9, |x| x % k == 0).into_iter();
    let first = even.next().is_some();
    out.line(&first)?; // expect: true
    for _x in even { n = 3; }
    out.line(&n)?; // expect: 3
    Ok(())
}
