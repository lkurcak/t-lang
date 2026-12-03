// Nor `unsafe`, which a kernel's caller, the launch, can't keep: a C
// function isn't the GPU's.
extern fn now() -> f32;

#[kernel]
fn k(i: usize, o: &mut f32) with unsafe {
// error: a kernel has no effects, and `k` has `unsafe`
    let _ = i;
    *o = now();
}

fn main() {}
