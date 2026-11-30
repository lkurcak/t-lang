# The ML and GPU path


Interest raised 2026-11-26 (ML/AI, reinforcement learning, GPUs; inspired by Bend). The
machine has an NVIDIA RTX 5070 (12 GB).

Not Bend's model: running arbitrary code on the GPU needs a runtime like HVM2's
interaction nets, which goes against having no runtime. Instead, a *checked kernel
subset*: a kernel is ordinary T `with {}` (effects already exclude alloc, panic and io),
refinements prove the indices (no bounds checks on the device), and disjoint per-thread
writes are a typing rule.

1. Floats: done, 0.109.0.
2. Math functions in T, correctly rounded: done, 0.110.0 (`exp`, `ln`, `pow`, `sin`, `cos`,
   `tanh` and eight more, `docs/102-math.md`) and 0.111.0 (the inverses, `cbrt`, `hypot`,
   `sin_pi` and `cos_pi`, `docs/103-more-math.md`).
3. CPU float speed: measured, 0.113.0 (`docs/105-float-speed.md`, `bench/float/`). T is as
   fast as Rust on n-body, spectral-norm, mandelbrot, a dot product and matrix multiplies, once
   built `-O3` with clang and, for loops over computed indices, `--release`. The math functions:
   0.114.0 (`docs/106-math-speed.md`) gave them `mul_add` for exact products and quick paths, so
   `exp` takes 4.4 ns (glibc 2.8) and the `f32` ones 2 to 2.7 times glibc's; the other `f64` ones
   0.115.0 (`docs/107-math-speed-rest.md`). Sums and dot products in a fixed order a machine
   adds side by side, never fast-math: 0.116.0 (`docs/108-sums.md`), five times as fast as in
   order. A matrix multiply needs none of it: in the order `i, k, j` its inner loop is `c[j] +=
   a * b[j]`, each element's sum in order, and vectorises as written (`bench/float/matmul.t`'s
   tiles).
4. MNIST: a matrix and neural-network library in t-libs, tested on MNIST, for numbers to
   compare with others: test accuracy and seconds per epoch, beside PyTorch on one CPU
   thread (library against library) and the same algorithm in plain Rust (language against
   language). Each model in turn is a check of what breaks: a linear model (about 92%), an
   MLP 784–128–10 (about 98%), a LeNet-style CNN (about 99%), a small residual net (skip
   connections); then Fashion-MNIST, the same format and harder. Supervised and seeded, so
   a wrong gradient shows as a wrong accuracy, unlike RL's noisy rewards.
   - Data: a script downloads and unzips it (T has no HTTP or gzip); T reads the IDX files.
   - Rows padded so none is a multiple of 2048 bytes: a column of 768 or 1024 `f64`s a row
     falls in one or two of the L1 cache's sets, and the naive multiply ran 3 and 8 times
     slower for it (`docs/105-float-speed.md`).
   - Expected friction: backward passes by hand, or a small tape of operations; index
     proofs in convolutions over shapes known only at run time (`(c * h + y) * w + x` isn't
     linear) against fixed-size arrays, whose indices prove easily; a normal distribution
     for initial weights (Box–Muller needs `ln` and `cos`); `f32` throughout.
5. An RL agent that learns a T game (t-maze, for example), on the same library.
6. FFI with pointers, plus linking shared libraries (also unlocks graphics, windowing and
   sqlite).
7. `std::gpu` over the CUDA driver API (libcuda: `cuMemAlloc`, `cuModuleLoadData`,
   `cuLaunchKernel`).
8. `#[kernel]` fns compiled by the C backend to CUDA C, then NVRTC, then PTX, with the same
   rules as on the CPU: `--fmad=false` (CUDA fuses `a * b + c` by default) and T's own math
   functions rather than CUDA's approximate ones. Tensor cores (bf16 and fp16; NVIDIA doesn't
   fully say how they round or in what order they add) only through a named operation that
   promises a bound on its error, not exact bits.

The GPU comes later, once the CPU versions are the bottleneck.
