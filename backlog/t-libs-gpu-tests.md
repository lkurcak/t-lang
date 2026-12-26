[← Backlog](../BACKLOG.md)

# t-libs' GPU tests, checked where they can't run

Found by the review of t-libs, 18 Dec 2026.

`tests/run.sh` runs a package's tests only where the C libraries its `links` name are, and
elsewhere skips them whole. So `cuda`'s and `nn_gpu`'s tests aren't even checked on CI, or on the
server the runner works on, neither of which has `libcuda`. Both check without a GPU, as `t check`
links nothing: with 0.143.0, `t check --deny-warnings cuda/tests/lib.t` passes in 0.7 s, and
`nn_gpu/tests/lib.t` in 4.8 s. t-libs#149 checked them so by hand.

- Where a library is missing, `run.sh` runs `t check --deny-warnings` of the tests in place of
  `t test`.
- The line it prints says they were checked and not run, where today it says "(its tests need
  cuda, which isn't here)".

No pull request since t-libs#135 (6 Dec, on 0.135.0) says they ran. Since then t-libs#149 changed
`cuda`'s `Arg` and `Function`, and sixteen releases of `t` came in, 0.136.0 to 0.143.0, each only
checked. `nn_gpu`'s tests compare its kernels, which `t` compiles to PTX, with `nn` compiled to C,
to the bit, so a release that changes either could fail them. Running them needs the PC: the next
session there runs `tests/run.sh`, and its pull request says it did, as t-libs#116 and #135 did.

## Since: found by the review of t-mnist, 26 Dec 2026

What T makes of the kernels can be compared with no GPU: `t build --release --emit-c gpu/main.t`, in
t-mnist, takes 20 s and has their PTX in it, as one string. From 0.135.0, the last release known to
have run on the GPU, and from 0.152.0, it's the same to the byte, all 22 kernels (590,499 bytes, by
clang 18), at t-mnist's pin and at t-libs' `9e20e3c` alike. So nothing in those releases changed what
the kernels work out. What's left to run on the PC is the host's side, which copies and launches, and
t-libs#149's change to it. t-mnist's own `tests/run.sh` trains on the GPU there, so run it too.
