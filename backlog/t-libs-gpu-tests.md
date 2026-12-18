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
