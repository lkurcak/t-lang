// `mul_add`: `x · a + b` rounded once, where `x * a + b` rounds twice.
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    // (1 + 2^-52)^2 is 1 + 2^-51 + 2^-104: the last term is lost when the
    // product is rounded first.
    let a: f64 = 1.0000000000000002;
    let b: f64 = -1.0000000000000004;
    out.line(&f"{a.mul_add(a, b)} {a * a + b}")?; // expect: 4.930380657631324e-32 0.0
    let x: f32 = 1.0000001;
    out.line(&f"{x.mul_add(x, -1.0000002)} {x * x - 1.0000002}")?; // expect: 1.4210855e-14 0.0
    // An exact product's rounding error: `p + e` is `a · b` exactly.
    let (u, v) = (0.1f64, 0.3f64);
    let p = u * v;
    out.line(&f"{p} {u.mul_add(v, -p)}")?; // expect: 0.03 1.6653345369377347e-18
    // A product past the greatest finite, plus minus infinity: the exact
    // product is finite, so the sum is minus infinity, not a NaN.
    let inf = f64::infinity();
    out.line(&f"{1e308f64.mul_add(10.0, -inf)} {1e308f64 * 10.0 - inf}")?;       // expect: -inf NaN
    out.line(&f"{0.0f64.mul_add(inf, 1.0)} {2.0f64.mul_add(3.0, f64::nan())}")?; // expect: NaN NaN
    // Zeros: `-0.0 · 1 + 0` is `0.0`; a product that underflows keeps its sign.
    out.line(&f"{(-0.0f64).mul_add(1.0, 0.0)} {1e-200f64.mul_add(-1e-200, 0.0)}")?; // expect: 0.0 -0.0
    // Subnormals: half the least, plus the least, is exactly 1.5 of it, which
    // rounds to even, 2 of it.
    out.line(&f"{5e-324f64.mul_add(0.5, 5e-324).to_bits()}")?; // expect: 2
    // Generic code sees it too.
    out.line(&f"{fma(2.0f32, 3.0, 1.0)} {fma(2.0f64, 3.0, 1.0)}")?; // expect: 7.0 7.0
    Ok(())
}

fn fma<F: Float>(x: F, a: F, b: F) -> F with {} { x.mul_add(a, b) }
