//! Kernels of every kind of parameter, compiled to PTX, which `main`
//! prints: what `tests/extern.rs` checks of it (docs/114-kernels.md).
// module main: f_twice, int, math, pairs, twice
use core::num::checked_add;

/// Each element twice its `a`'s.
#[kernel]
fn twice(i: usize, o: &mut f32, a: &[f32]) with {} {
    if i < a.len() {
        *o = a[i] * 2.0;
    }
}

/// Named as C's type is: a kernel's name is its PTX's, whatever C makes
/// of it.
#[kernel]
fn int(_: usize, o: &mut i32, a: &i32) with {} {
    *o = *a / 2;
}

/// Named as the C backend names `twice`'s copy.
#[kernel]
fn f_twice(i: usize, o: &mut f32, a: &f32, b: &[f32]) with {} {
    let x = match i < b.len() {
        true => b[i],
        false => 0.0,
    };
    *o = *a - x;
}

/// Core's math, which runs on the GPU as on the CPU: a `mul_add`, which
/// is an `fma.rn`, and every other operation rounded on its own.
#[kernel]
fn math(_: usize, o: &mut f64, x: &f64, y: f64, z: f32) with {} {
    let x = *x;
    *o = x.exp() * y + x.sqrt() / y - x.mul_add(y, 1.0) + (f32::nearest_f64(x) * z + z / 3.0) as f64;
}

/// Arrays, elements and values, and a closure.
#[kernel]
fn pairs(i: usize, o: &mut [f32; 2], p: &[u64; 2], k: [f32; 2]) with {} {
    let add = |a: u64, b: u64| -> u64 {
        match checked_add(a, b) {
            Some(s) => s,
            None => 0,
        }
    };
    let s = add(p[0], p[1]);
    let n = match checked_add(s, i as u64) {
        Some(n) => n,
        None => 0,
    };
    *o = [k[0] * ((n % 1024) as f32), k[1]];
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line("== main")?;
    if let Some(text) = core::gpu::ptx().to_str() {
        out.line(text)?;
    }
    Ok(())
}
