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
4. MNIST: done, 2026-11-30. t-libs' `matrix` (`Matrix<F>`, products in a fixed order, four
   `k`s at a time, shapes in their types) and `nn` (the `Layer` trait with measures in its
   contracts, `Seq`/`Residual` as types, Linear, Relu, Conv2d by im2col in PyTorch's layout,
   MaxPool2d, MeanPool, softmax cross-entropy, gradient checks in `f64`), trained by t-mnist
   (lkurcak/t-mnist) from a linear model to a residual net; Rust prints the same bits every
   epoch, PyTorch starts from the same weights. Results in t-mnist's README; what it found in
   [mnist-findings.md](mnist-findings.md) and t-libs' `FRICTION.md`. Fixed on the way, 0.116.1:
   equality bounds on a type parameter in impl headers and signatures, `List::filled`.
5. An RL agent: done, 2026-12-03. t-maze's agent learns to walk mazes it hasn't seen, seeing
   only the squares around it, by A2C with GAE (an actor and a critic, Adam) on `nn`, which
   gained a model's weights as one list, `optim::Adam`, `loss::policy_gradient` and
   `squared_error` (t-libs#108). After 3000 lessons, 17 s on one core, it gets out of 99 or 100
   new mazes in 2.65 to 3.28 times the quickest way's time; a hand on the wall takes 4.23. A
   PyTorch prototype chose the design (DQN didn't learn it). Results in t-maze's README; what it
   found in [agent-findings.md](agent-findings.md).
6. FFI with pointers, plus linking shared libraries: done, 0.120.0 (`docs/112-ffi.md`). An
   import is lent references and slices for the call, `Ptr` is what C keeps, `CStr` its
   strings, libraries may import, and `links` in `t.toml`; a vector add through CUDA's driver
   API ran on the RTX 5070.
7. A `cuda` library over the CUDA driver API: done, 0.121.0 (`docs/113-plain.md`). t-libs'
   `cuda` holds a `Buffer<T>` of any `Plain` type, copied by imports generic in it, and
   launches kernels, checking their arguments against what they take; its PTX matrix product
   gives `matrix::mul`'s bits. Retrospective 24 (0.122.1) found the GPU reaches the host's
   memory, so PTX written by hand is `unsafe` to load, and a kernel of T's is launched given
   what `ptx()` says each of its parameters is.
8. Kernels in T on the GPU: done, 0.122.0 (`docs/114-kernels.md`). A `#[kernel]` is an
   ordinary function `with {}` that takes its thread's own element of each buffer, so threads'
   writes are disjoint by their types; clang compiles the C backend's C to PTX (no CUDA toolkit
   here, so no NVRTC), every float operation `.rn` and `fma` only from `mul_add`, and
   `core::gpu::ptx()` gives it to t-libs' `cuda`. Its matrix product gives `matrix::mul`'s
   bits, and T's math functions the CPU's, on the RTX 5070. Tensor cores (bf16 and fp16;
   NVIDIA doesn't fully say how they round or in what order they add) only through a named
   operation that promises a bound on its error, not exact bits.

9. `nn` on the GPU: done, 2026-12-04. t-libs' `nn_gpu` has `nn`'s layers as kernels of T's, a
   thread an element, each sum in `nn`'s order, so t-mnist trained on the RTX 5070 prints the
   CPU's bits: LeNet-5 in 0.68 s an epoch against 6.9 on a core (5.6 built for this machine),
   the residual net in 1.9 against 34. No shared memory: the slow kernel, a convolution's
   weight gradient, was one sum in order over the batch, and `nn` now sums each image's apart.

The GPU came after the CPU versions, and gives their bits.
