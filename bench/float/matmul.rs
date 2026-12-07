//! `n` by `n` matrices multiplied, row by row in a vector each: naively,
//! or in tiles of 64 by 64. The same algorithm as `matmul.t`.

fn naive(n: usize, a: &[f64], b: &[f64], c: &mut [f64]) {
    for i in 0..n {
        for j in 0..n {
            let mut s = 0.0;
            for k in 0..n {
                s = s + a[i * n + k] * b[k * n + j];
            }
            c[i * n + j] = c[i * n + j] + s;
        }
    }
}

const TILE: usize = 64;

fn tiled(n: usize, a: &[f64], b: &[f64], c: &mut [f64]) {
    for ii in (0..n).step_by(TILE) {
        let ie = (ii + TILE).min(n);
        for kk in (0..n).step_by(TILE) {
            let ke = (kk + TILE).min(n);
            for jj in (0..n).step_by(TILE) {
                let je = (jj + TILE).min(n);
                for i in ii..ie {
                    for k in kk..ke {
                        let aik = a[i * n + k];
                        for j in jj..je {
                            c[i * n + j] = c[i * n + j] + aik * b[k * n + j];
                        }
                    }
                }
            }
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let n = args
        .next()
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(64);
    let tile = args.next().is_some_and(|s| s == "tiled");
    let mut a = vec![0.0; n * n];
    let mut b = vec![0.0; n * n];
    let mut c = vec![0.0; n * n];
    for i in 0..n * n {
        a[i] = ((i % 7) as f64) * 0.25;
        b[i] = ((i % 5) as f64) * 0.5;
    }
    if tile {
        tiled(n, &a, &b, &mut c);
    } else {
        naive(n, &a, &b, &mut c);
    }
    let mut sum = 0.0;
    for i in 0..n * n {
        sum = sum + c[i];
    }
    println!("{sum:?}");
}
