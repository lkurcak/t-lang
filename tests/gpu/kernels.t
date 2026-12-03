//! Kernels of every kind of parameter, compiled to PTX, which `main`
//! prints: what `tests/extern.rs` checks of it (docs/114-kernels.md).
// module main: f_twice, int, math, pairs, tiny, twice
// params twice: Write(4) All(4)
// params int: Write(4) Read(4)
// params f_twice: Write(4) Read(4) All(4)
// params math: Write(8) Read(8) Value(8) Value(4)
// params pairs: Write(8) Read(16) Value(8)
// params tiny: Write(1) Read(1) Value(2)
// params nope: none
use core::fmt::Write;
use core::gpu::Ptx;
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

/// The smallest of each: a byte to write, a byte to read, and two to take.
#[kernel]
fn tiny(_: usize, o: &mut u8, a: &i8, b: u16) with {} {
    *o = match (*a < 0, b > 255) {
        (true, _) | (_, true) => 0,
        _ => 1,
    };
}

/// What `ptx` says kernel `name` takes, as `params NAME: Write(4) All(4)`.
fn params<W: Write>(out: &mut W, ptx: Ptx, name: &str) -> Result<(), W::Error> with W::e {
    out.put(&f"params {name}:")?;
    match ptx.params(name) {
        Some(params) => {
            for p in params {
                out.put(&f" {p:?}")?;
            }
        },
        None => out.write_str(" none")?,
    }
    out.write_str("\n")
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    for name in ["twice", "int", "f_twice", "math", "pairs", "tiny", "nope"] {
        params(&mut out, core::gpu::ptx(), name)?;
    }
    out.line("== main")?;
    if let Some(text) = core::gpu::ptx().text().to_str() {
        out.line(text)?;
    }
    Ok(())
}
