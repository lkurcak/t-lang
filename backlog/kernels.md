# Kernels in T, on the GPU

Item 8 of [the ML path](ml-path.md): `#[kernel]` functions, ordinary T `with {}` whose indices
refinements prove, compiled for the GPU and launched by t-libs' `cuda` (step 113, 0.121.0).

## What's there

- **`cuda` in t-libs** loads PTX (`Module::load`), finds a kernel by name, and launches it
  safely: `Function::launch` checks its arguments' count and sizes against the kernel's
  (`cuFuncGetParamInfo`, a driver of CUDA 12.4 or later), and `Buffer<T>` holds any `Plain`
  `T` in the GPU's memory. A context is made current before each call (CUDA loads, allocates
  and unloads in the thread's current one).
- **PTX by hand, rounding as T's.** `cuda/tests/lib.t`'s matrix product, 40 lines of PTX that
  add `k` from 0 up with each product and sum rounded on its own (`mul.rn.f32`, `add.rn.f32`,
  which `ptxas` doesn't contract), gives `matrix::mul`'s bits at five shapes on the RTX 5070;
  a `fma.rn.f32` in their place doesn't. So a kernel's floats can be T's to the bit.

## What it found

- **No toolkit here.** The machine has the driver (`/usr/lib/libcuda.so`, 620.73.04) but not
  the CUDA toolkit, so no NVRTC (`libnvrtc`) and no `nvcc`; PTX through `cuModuleLoadData`
  needs neither. The ML path's first plan compiled kernels to CUDA C, then through NVRTC.
  Without the toolkit, T writes PTX itself, which the C backend's shape (one statement per
  operation, after monomorphisation) suits, and which keeps T's rounding in its own hands: an
  explicit `.rn` on every `add`, `sub` and `mul` of floats, `fma` only for `mul_add`.
- **What a kernel needs of T:** its thread's index (`%tid`, `%ctaid`, `%ntid`), global
  memory reads and writes through a buffer's address, with the index proved in range, and the
  rule that threads write disjoint places, which is the design question: a refinement that
  ties a write's index to the thread's (`out[i]` where `i == thread()`), or a type for a
  slice split among threads.
- **What it can't use:** `alloc`, `panic` and `io`, which its effects say, and CUDA's
  approximate math functions: core's, written in T, compile for it as for the CPU.
