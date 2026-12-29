// The type of what `over` gives says what its argument does, which here is
// `over`'s own again, two deep, of what calls `over`. What each does is
// found once for them all: worked out in one another, they'd never end.
fn low(n: u64) -> u64 { n % 50 }

fn over<G: Fn(u64) -> u64 + Discard>(n: u64, g: G) -> impl Fn(u64) -> u64 + Discard {
    move |p: u64| if n == 0 {
        low(p)
    } else {
        let m = n - 1;
        low(g(p)) + low(over(m, over(m, first(m)))(p / 2))
    }
}

fn first(n: u64) -> impl Fn(u64) -> u64 + Discard {
    move |p: u64| if n == 0 {
        low(p)
    } else {
        let m = n - 1;
        let h = over(m, first(m));
        let k = move |z: u64| h(z);
        low(k(p)) + if p == 1000 { panic("a thousand") } else { 2 }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let h = over(2, over(1, |q: u64| low(q) + 5));
    let twice = move |x: u64| h(h(x));
    out.line(twice(3))?;  // expect: 37
    out.line(first(2)(9)) // expect: 17
}
