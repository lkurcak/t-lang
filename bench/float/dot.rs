//! A dot product of two vectors of `n` floats, `reps` times, one element
//! changed between each: a sum in order. The same algorithm as `dot.t`.

fn dot(a: &[f64], b: &[f64]) -> f64 {
    let mut s = 0.0;
    for i in 0..a.len() {
        s = s + a[i] * b[i];
    }
    s
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1000);
    let reps = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(100);
    let mut a = vec![0.0; n];
    let mut b = vec![0.0; n];
    for i in 0..n {
        a[i] = ((i % 7) as f64) * 0.25;
        b[i] = ((i % 5) as f64) * 0.5;
    }
    let mut total = 0.0;
    for r in 0..reps {
        if n > 0 {
            let i = r % n;
            b[i] = b[i] + 1.0;
        }
        total = total + dot(&a, &b);
    }
    println!("{total:?}");
}
