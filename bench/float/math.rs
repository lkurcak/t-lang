//! `n` calls of a math function, `exp`, `ln`, `sin` or `tanh`, at points
//! evenly apart, summed. The same algorithm as `math.t`; Rust's functions
//! are the C library's.

fn sum(f: impl Fn(f64) -> f64, n: usize, x: f64, step: f64) -> f64 {
    let mut x = x;
    let mut s = 0.0;
    for _ in 0..n {
        s = s + f(x);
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
        "ln" => sum(|x: f64| x.ln(), n, 0.001, 1e-4),
        "sin" => sum(|x: f64| x.sin(), n, -10.0, 2e-6),
        _ => sum(|x: f64| x.tanh(), n, -10.0, 2e-6),
    };
    println!("{s:?}");
}
