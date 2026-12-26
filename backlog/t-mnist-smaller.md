[← Backlog](../BACKLOG.md)

# Smaller ones in t-mnist

Found by the reviews of t-mnist, 19 and 26 Dec 2026.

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
  would train on to the last epoch. So does `main.t`, as long as nothing flushes its lines. An error
  type that holds either would let it stop, and write the message to stderr.
- **`Set`'s doc** says each image is a row of `side * side` values, in `idx/lib.t` and
  `rust/src/idx.rs`. The reader takes `rows * cols`, square or not.
- **A command line it can't use.** Tried in a copy of `main.t`, on 0.152.0:
  - It exits 0 with no model, an unknown one, or no data. Since 0.144.0 `main` can give back a
    `std::ExitCode`, 2 for the command line and 1 for the rest, as t-grep does. The Rust port exits
    1, but 0 with no model.
  - An `EPOCHS` that isn't a number is taken for none said: `t-mnist cnn data/mnist 1O` trains for
    five epochs. The Rust port does the same.
  - `EPOCHS` of 4294967295 stops it with "integer overflow" (`main.t:140`), before the first:
    `for e in 1..=plan.epochs` doesn't, and it's what Rust has.
- **What could be said shorter**, tried in the same copy, with the same bits:
  - `match model { "linear" => .., .. }` of the `&'static str` that `os.args.get(0)` gives, in place of
    a `String` and four `model.as_str() == ..`. `dir` is `os.args.get(1).unwrap_or("data/mnist")`.
    FRICTION.md's `model.as_str() == "linear"` then has no example here, though a `String` still
    can't be compared with a literal.
  - `epoch`'s `order` is filled by `for i in 0..n { order.push(i); }`, with no `invariant`, once
    the batches are cut from what's left of it: `let k = min(size, rest.len());`, `rest.slice(0..k)`,
    then `rest = rest.slice(k..rest.len())`. `start + size`, which could overflow, goes too.
