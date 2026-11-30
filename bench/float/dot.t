//! A dot product of two vectors of `n` floats, `reps` times, one element
//! changed between each, so no compiler can do it once: a sum in order, as
//! IEEE 754 and the language say; or, given `lanes`, `a.dot(b)`, in the
//! order `Float::sum` says, which a machine adds side by side
//! (docs/108-sums.md). The values' sum depends on the order, so each
//! language's answer shows that it added in the same one.

use alloc::list::List;

fn dot(a: &[f64], b: { b: &[f64] | b.len() == a.len() }) -> f64 with {} {
    let mut s = 0.0;
    for i in 0..a.len() {
        s = s + a[i] * b[i];
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let n = match os.args.get(0) {
        Some(s) => s.parse::<usize>().unwrap_or(1000),
        None => 1000,
    };
    let reps = match os.args.get(1) {
        Some(s) => s.parse::<usize>().unwrap_or(100),
        None => 100,
    };
    let lanes = match os.args.get(2) {
        Some(s) => s == "lanes",
        None => false,
    };
    let mut a = List::filled(n, 0.0);
    let mut b = List::filled(n, 0.0);
    for i in 0..n {
        a[i] = 1.0 / f64::nearest(i + 1);
        b[i] = (i % 5) as f64 * 0.5 - 1.0;
    }
    let mut total = 0.0;
    for r in 0..reps {
        if n > 0 {
            let i = r % n;
            b[i] = b[i] + 1.0;
        }
        let d = if lanes {
            a.as_slice().dot(b.as_slice())
        } else {
            dot(a.as_slice(), b.as_slice())
        };
        total = total + d;
    }
    out.line(&total)?;
    Ok(())
}
