// A call made only for what it proves, `by f(x);`, and never run
// (docs/139-by.md): what it ensures, and what its result's type says, are
// known after it, as after any call.
fn even(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 {
    if n > 0 {
        by even(n - 1);
    }
}
fn sum_to(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} ends by n {
    if n == 0 { 0 } else { sum_to(n - 1) + n as u64 }
}
// What a closure does isn't done where it's made, so it leads back to
// nothing.
fn even_too(n: u32) with {} ends by n ensures n * (n + 1) % 2 == 0 {
    let _any = |m: u32| { by even_too(m) };
    if n > 0 {
        by even_too(n - 1);
    }
}
// By a lemma, and by the slow way to do the same, which would run out of
// stack.
fn gauss(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
    by even_too(n);
    n as u64 * (n as u64 + 1) / 2
}
fn gauss_too(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
    by sum_to(n);
    n as u64 * (n as u64 + 1) / 2
}

// The numbers below the diagonal of a square, row after row, by a method's
// lemma, called by each way to write a call, and given calls, places and
// each operator.
#[derive(Discard)]
struct Triangle { high: { h: u32 | h <= 1000 } }

impl Triangle {
    fn evens(&self, y: u32) with {} ends ensures y > self.high || y * (y + 1) % 2 == 0 {
        by even(y);
    }
    fn row(&self, y: { y: u32 | y <= self.high }) -> { s: u32 | 2 * s == y * (y + 1) } with {} {
        by self.evens(y);
        y * (y + 1) / 2
    }
    fn row_too(&self, y: { y: u32 | y <= self.high }) -> { s: u32 | 2 * s == y * (y + 1) } with {} {
        by Triangle::evens(&*self, y + 1 - 1);
        y * (y + 1) / 2
    }
}
fn half(n: u32) -> { h: u32 | 2 * h <= n && n <= 2 * h + 1 } with {} ends { n / 2 }

// By a path from the module it's in, and from the package's root.
mod deep {
    pub fn row(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
        by super::even(n);
        n as u64 * (n as u64 + 1) / 2
    }
    pub fn row_too(n: u32) -> { s: u64 | 2 * s == n * (n + 1) } with {} {
        by crate::even(n);
        n as u64 * (n as u64 + 1) / 2
    }
}

// Of what's behind a reference, in a loop, a closure and a const.
fn total(a: &[u32]) -> u64 with panic {
    let mut t: u64 = 0;
    for i in 0..a.len() {
        by even(a[i]);
        by even(half(half(a[i])));
        by takes(if_less((a[i] < 7 && i > 0) || i == 3), 1.5, [a[i]; 2], ("a", 'b'), 0..a.len());
        t += gauss(a[i]);
    }
    t
}
fn if_less(b: bool) -> { n: u32 | n <= 1 } with {} ends {
    if b { 1 } else { 0 }
}
fn takes(
    _n: { n: u32 | n <= 1 },
    _x: f64,
    _a: [u32; 2],
    _t: (&str, char),
    _r: core::ops::Range<usize>,
) with {} ends {}
const FAR: u64 = {
    by even(4000000000);
    gauss(4000000000)
};

// Of a type whose impl ends, and of one that's made there.
trait Weighs {
    fn weight(&self) -> { w: u32 | w <= 9 } with {};
}
impl Weighs for Triangle {
    fn weight(&self) -> { w: u32 | w <= 9 } with {} ends { 3 }
}
fn light<T: Weighs>(t: &T, n: u32) with {} ends ensures n + 9 > 8 {
    let _ = t.weight();
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&gauss(4000000000))?;
    out.line(&gauss_too(4000000000))?;
    let g = Triangle { high: 1000 };
    out.line(&g.row(1000))?;
    out.line(&g.row_too(999))?;
    by light(&g, 1);
    by light(&Triangle { high: g.high }, 1);
    out.line(&total(&[3, 4, 5]))?;
    out.line(&(deep::row(6) + deep::row_too(7)))?;
    let tri = |n: u32| -> u64 {
        by even(n);
        gauss(n)
    };
    out.line(&tri(100))?;
    out.line(&FAR)?;
    Ok(())
}
// expect: 8000000002000000000
// expect: 8000000002000000000
// expect: 500500
// expect: 499500
// expect: 31
// expect: 49
// expect: 5050
// expect: 8000000002000000000
