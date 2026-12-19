[← Backlog](../BACKLOG.md)

# Smaller ones in t-mnist

Found by the review of t-mnist, 19 Dec 2026.

- **`CLAUDE.md` names `backlog/ml-path.md`** in t-lang, for "the ML path". That file was removed
  on 5 Dec, with all nine of its items done (t-lang#201). What MNIST found that's still open is in
  `backlog/mnist-findings.md`.
- **FRICTION.md still waits for a manifest of several programs.** Its "A GPU only where there is
  one" says t-lang's backlog has one. Step 133 (0.141.0) brought `programs` in a `t.toml`, and it
  doesn't help: a package's programs share its dependencies, so `cuda` would link `libcuda` into
  the trainer on the CPU too. `gpu/` keeps its own `t.toml`, and the entry can say why.
- **`gpu/main.t`'s output.** It writes "no model called X" to stdout, where `main.t` writes it to
  stderr. It also drops every error writing its lines (`let _ = out.line(..)`), because `start`
  and `run` give back `cuda`'s `Error`. Read from the code, not run: with its stdout closed, it
  would train on to the last epoch, where `main.t` stops at the next line. An error type that holds
  either would let it stop as `main.t` does, and write the message to stderr.
- **`Set`'s doc** says each image is a row of `side * side` values, in `idx/lib.t` and
  `rust/src/idx.rs`. The reader takes `rows * cols`, square or not.
