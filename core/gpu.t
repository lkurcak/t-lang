//! The GPU: kernels, functions it runs a thread of for each index, and
//! their code, PTX, NVIDIA's (docs/114-kernels.md).
//!
//! A kernel is an ordinary function, `#[kernel]`, with no effects. Its
//! first parameter is its thread's index, `i`; an `&mut T` or `&T` is the
//! thread's own element `i` of a buffer, a `&[T]` a whole buffer, which
//! every thread reads, and a value, of a `Plain` type, the same for every
//! thread. It runs for each index below the length of every buffer it's
//! given an element of: what it does is what this loop does, in whatever
//! order, to the bit, but for a NaN's,
//!
//! ```text
//! for i in 0..out.len() { add(i, &mut out[i], &a[i], &b[i]) }
//! ```
//!
//! as each thread writes its own elements, and reads only what none writes.
//! A library such as t-libs' `cuda` loads `ptx()`, and launches each
//! kernel by its name.

use crate::ffi::CStr;

/// The PTX of the kernels of the package that calls it, one PTX module,
/// each by its function's name: what `t build` compiled them to, with
/// clang, which must have its NVPTX target. The interpreter can't make it.
#[intrinsic]
export fn ptx() -> CStr<'static>;
