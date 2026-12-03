//! A library's kernels, in a PTX module of their own.
use core::ffi::CStr;

/// Each element `s` times its `a`'s.
#[kernel]
fn scale(_: usize, o: &mut f32, a: &f32, s: f32) with {} {
    *o = *a * s;
}

/// Named as the program's is: each package's PTX is its own.
#[kernel]
fn twice(_: usize, o: &mut f64, a: &f64) with {} {
    *o = *a + *a;
}

/// The PTX of this package's kernels.
export fn ptx() -> CStr<'static> with {} { core::gpu::ptx() }
