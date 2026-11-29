//! The mandelbrot of the Computer Language Benchmarks Game: which points
//! of an `n` by `n` grid over [-1.5, 0.5] by [-1, 1] stay within 2 of 0
//! for 50 steps of z² + c. The same algorithm as `mandelbrot.t`.

fn main() {
    let n = std::env::args()
        .nth(1)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(200);
    let size = n as f64;
    let mut count = 0u64;
    for y in 0..n {
        let ci = 2.0 * (y as f64) / size - 1.0;
        for x in 0..n {
            let cr = 2.0 * (x as f64) / size - 1.5;
            let mut zr = 0.0;
            let mut zi = 0.0;
            let mut tr = 0.0;
            let mut ti = 0.0;
            let mut i = 0;
            while i < 50 && tr + ti <= 4.0 {
                zi = 2.0 * zr * zi + ci;
                zr = tr - ti + cr;
                tr = zr * zr;
                ti = zi * zi;
                i = i + 1;
            }
            if tr + ti <= 4.0 {
                count = count + 1;
            }
        }
    }
    println!("{count}");
}
