//! `n` calls of a math function, of `f64` or of `f32` (`expf` and so on),
//! at points evenly apart, summed. The same algorithm as `math.t`; Rust's
//! functions are the C library's.

fn sum(f: impl Fn(f64) -> f64, n: usize, x: f64, step: f64) -> f64 {
    let mut x = x;
    let mut s = 0.0;
    for _ in 0..n {
        s = s + f(x);
        x = x + step;
    }
    s
}

fn sum32(f: impl Fn(f32) -> f32, n: usize, x: f32, step: f32) -> f64 {
    let mut x = x;
    let mut s = 0.0;
    for _ in 0..n {
        s = s + f(x) as f64;
        x = x + step;
    }
    s
}

fn main() {
    let mut args = std::env::args().skip(1);
    let f = args.next().unwrap_or_else(|| "exp".to_string());
    let n = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1000);
    let s = match f.as_str() {
        "exp" => sum(|x: f64| x.exp(), n, -10.0, 2e-6),
        "exp2" => sum(|x: f64| x.exp2(), n, -10.0, 2e-6),
        "ln" => sum(|x: f64| x.ln(), n, 0.001, 1e-4),
        "log2" => sum(|x: f64| x.log2(), n, 0.001, 1e-4),
        "sin" => sum(|x: f64| x.sin(), n, -10.0, 2e-6),
        "cos" => sum(|x: f64| x.cos(), n, -10.0, 2e-6),
        "tan" => sum(|x: f64| x.tan(), n, -1.5, 3e-7),
        "atan" => sum(|x: f64| x.atan(), n, -10.0, 2e-6),
        "pow" => sum(|x: f64| x.powf(1.7), n, 0.001, 1e-4),
        "tanh" => sum(|x: f64| x.tanh(), n, -10.0, 2e-6),
        "expf" => sum32(|x: f32| x.exp(), n, -10.0, 2e-6),
        "lnf" => sum32(|x: f32| x.ln(), n, 0.001, 1e-4),
        "sinf" => sum32(|x: f32| x.sin(), n, -10.0, 2e-6),
        "cosf" => sum32(|x: f32| x.cos(), n, -10.0, 2e-6),
        _ => sum32(|x: f32| x.tanh(), n, -10.0, 2e-6),
    };
    println!("{s:?}");
}
