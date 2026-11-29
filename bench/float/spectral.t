//! The spectral-norm of the Computer Language Benchmarks Game: the
//! largest singular value of an `n` by `n` matrix, by ten steps of the
//! power method.

use alloc::list::List;

/// The matrix's element at `i`, `j`.
fn a(i: usize, j: usize) -> f64 with panic {
    1.0 / (((i + j) * (i + j + 1) / 2 + i + 1) as f64)
}

/// `out` is the matrix times `v`.
fn mul_av(v: &[f64], out: { o: &mut [f64] | o.len() == v.len() }) with panic {
    for i in 0..v.len() {
        let mut s = 0.0;
        for j in 0..v.len() {
            s = s + a(i, j) * v[j];
        }
        out[i] = s;
    }
}

/// `out` is the matrix's transpose times `v`.
fn mul_atv(v: &[f64], out: { o: &mut [f64] | o.len() == v.len() }) with panic {
    for i in 0..v.len() {
        let mut s = 0.0;
        for j in 0..v.len() {
            s = s + a(j, i) * v[j];
        }
        out[i] = s;
    }
}

/// `out` is the transpose times the matrix times `v`, by way of `tmp`.
fn mul_atav(
    v: &[f64],
    out: { o: &mut [f64] | o.len() == v.len() },
    tmp: { t: &mut [f64] | t.len() == v.len() },
) with panic {
    mul_av(v, tmp);
    mul_atv(tmp, out);
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let n = match os.args.get(0) {
        Some(s) => s.parse::<usize>().unwrap_or(100),
        None => 100,
    };
    let mut u = List::filled(n, 1.0);
    let mut v = List::filled(n, 0.0);
    let mut tmp = List::filled(n, 0.0);
    for _ in 0..10usize {
        mul_atav(u.as_slice(), v.as_mut_slice(), tmp.as_mut_slice());
        mul_atav(v.as_slice(), u.as_mut_slice(), tmp.as_mut_slice());
    }
    let mut vbv = 0.0;
    let mut vv = 0.0;
    for i in 0..n {
        vbv = vbv + u[i] * v[i];
        vv = vv + v[i] * v[i];
    }
    out.line(&f"{(vbv / vv).sqrt():.9}")?;
    Ok(())
}
