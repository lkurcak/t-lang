//! `n` calls of a math function, of `f64` or of `f32` (`expf` and so on),
//! at points evenly apart over a range where it's ordinary, summed.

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

/// The same, of `f32`s, summed in `f64`.
fn sum32<F: Fn(f32) -> f32 with {} + Discard>(f: F, n: usize, x: f32, step: f32) -> f64 with {} {
    let mut x = x;
    let mut s = 0.0;
    for _ in 0..n {
        s = s + f(x) as f64;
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
        "exp2" => sum(|x: f64| x.exp2(), n, -10.0, 2e-6),
        "ln" => sum(|x: f64| x.ln(), n, 0.001, 1e-4),
        "log2" => sum(|x: f64| x.log2(), n, 0.001, 1e-4),
        "sin" => sum(|x: f64| x.sin(), n, -10.0, 2e-6),
        "cos" => sum(|x: f64| x.cos(), n, -10.0, 2e-6),
        "tan" => sum(|x: f64| x.tan(), n, -1.5, 3e-7),
        "atan" => sum(|x: f64| x.atan(), n, -10.0, 2e-6),
        "pow" => sum(|x: f64| x.pow(1.7), n, 0.001, 1e-4),
        "tanh" => sum(|x: f64| x.tanh(), n, -10.0, 2e-6),
        "exp_m1" => sum(|x: f64| x.exp_m1(), n, -10.0, 2e-6),
        "ln_1p" => sum(|x: f64| x.ln_1p(), n, -0.999, 1e-4),
        "sinh" => sum(|x: f64| x.sinh(), n, -10.0, 2e-6),
        "cosh" => sum(|x: f64| x.cosh(), n, -10.0, 2e-6),
        "asin" => sum(|x: f64| x.asin(), n, -1.0, 2e-7),
        "acos" => sum(|x: f64| x.acos(), n, -1.0, 2e-7),
        "atan2" => sum(|x: f64| x.atan2(1.3), n, -10.0, 2e-6),
        "asinh" => sum(|x: f64| x.asinh(), n, -10.0, 2e-6),
        "acosh" => sum(|x: f64| x.acosh(), n, 1.0, 2e-6),
        "atanh" => sum(|x: f64| x.atanh(), n, -1.0, 2e-7),
        "cbrt" => sum(|x: f64| x.cbrt(), n, -10.0, 2e-6),
        "hypot" => sum(|x: f64| x.hypot(1.3), n, -10.0, 2e-6),
        "sin_pi" => sum(|x: f64| x.sin_pi(), n, -10.0, 2e-6),
        "cos_pi" => sum(|x: f64| x.cos_pi(), n, -10.0, 2e-6),
        "expf" => sum32(|x: f32| x.exp(), n, -10.0, 2e-6),
        "lnf" => sum32(|x: f32| x.ln(), n, 0.001, 1e-4),
        "sinf" => sum32(|x: f32| x.sin(), n, -10.0, 2e-6),
        "cosf" => sum32(|x: f32| x.cos(), n, -10.0, 2e-6),
        _ => sum32(|x: f32| x.tanh(), n, -10.0, 2e-6),
    };
    out.line(&s)?;
    Ok(())
}
