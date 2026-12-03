// Kernels (docs/114-kernels.md) are ordinary functions: on the CPU, a loop
// over the indices runs one as the GPU would. Every kind of parameter, an
// alias of each, written lifetimes, a closure, core's math, and effects
// inferred as none.
use core::num::checked_mul;

type Index = usize;
type Out<'a> = &'a mut f32;

#[kernel]
fn scaled<'a, 'b>(i: Index, o: Out<'a>, a: &'b f32, b: &[f32], s: [f32; 2]) with {} {
    let pick = |j: usize| -> f32 {
        match j < b.len() {
            true => b[j],
            false => s[1],
        }
    };
    *o = *a * s[0] + pick(i);
}

/// Effects inferred: none.
#[kernel]
fn squares(i: usize, o: &mut u64, n: u32) {
    let sq = match checked_mul(i, i) {
        Some(sq) => sq,
        None => 0,
    };
    *o = match sq < n as usize {
        true => sq as u64,
        false => 0,
    };
}

#[kernel]
fn roots(_: usize, o: &mut [f64; 2], x: &f64) with {} {
    *o = [x.sqrt(), x.exp()];
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let a = [1.0f32, 2.0, 3.0];
    let b = [10.0f32, 20.0];
    let mut o = [0.0f32; 3];
    let (os_, as_) = (o.as_mut_slice(), a.as_slice());
    for i in 0..os_.len() {
        if i < as_.len() {
            scaled(i, &mut os_[i], &as_[i], b.as_slice(), [2.0, -1.0]);
        }
    }
    out.line(&f"{o:?}")?; // expect: [12.0, 24.0, 5.0]
    let mut sq = [0u64; 5];
    for i in 0..5 {
        squares(i, &mut sq[i], 10);
    }
    out.line(&f"{sq:?}")?; // expect: [0, 1, 4, 9, 0]
    let mut r = [0.0f64; 2];
    roots(0, &mut r, &4.0);
    out.line(&f"{r:?}")?; // expect: [2.0, 54.598150033144236]
    Ok(())
}
