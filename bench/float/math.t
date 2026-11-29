//! `n` calls of a math function, `exp`, `ln`, `sin` or `tanh`, at points
//! evenly apart over a range where it's ordinary, summed.

/// `f` at `n` points from `x`, `step` apart, summed.
fn sum<F: Fn(f64) -> f64 with {} + Discard>(f: F, n: usize, x: f64, step: f64) -> f64 with {} {
    let mut x = x;
    let mut s = 0.0;
    for _ in 0..n {
        s = s + f(x);
        x = x + step;
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let f = match os.args.get(0) {
        Some(s) => s,
        None => "exp",
    };
    let n = match os.args.get(1) {
        Some(s) => s.parse::<usize>().unwrap_or(1000),
        None => 1000,
    };
    let s = match f {
        "exp" => sum(|x: f64| x.exp(), n, -10.0, 2e-6),
        "ln" => sum(|x: f64| x.ln(), n, 0.001, 1e-4),
        "sin" => sum(|x: f64| x.sin(), n, -10.0, 2e-6),
        _ => sum(|x: f64| x.tanh(), n, -10.0, 2e-6),
    };
    out.line(&s)?;
    Ok(())
}
