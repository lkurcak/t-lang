[← Backlog](../BACKLOG.md)

# What t-mnist's tests miss

Found by the reviews of t-mnist, 19 and 26 Dec 2026, the second with t 0.152.0. `tests/run.sh`
trains each model for an epoch or two in T and in Rust and compares every bit, so nothing in the
arithmetic gets past it. What does, each tried in a copy, comparing `linear` and `mlp` alone:

- **How a program ends.** `"$prog" .. | sed ..` hides its status: with a `panic` as the last line of
  `main`, T's trainer exits 101 after every run, and `tests/run.sh` passes. So does a Rust port that
  exits 1.
- **What it does unasked.** Every run says its directory and its epochs, so with `linear` training
  500 epochs by default, or looking in `data/none`, the tests pass. Nothing checks the README's
  accuracies, which are of the default epochs.
- **`idx/`'s warnings.** `t check --deny-warnings` of `main.t` and of `gpu/main.t` leaves out a
  dependency's (`tests/t/pkg_dep_warnings`): an unused import and an unused variable put in
  `idx/lib.t` pass.
- **`gpu/`, where there's no GPU.** With its LeNet made by `Conv2d::he`, or its linear model
  trained at a rate of 0.2, the tests pass. Only the PC can tell.

It also takes 2 min 19 s on the server, as its eight runs, a thread each, go one after another. CI
runs it twice for every release of T.

## The fix

- `t check --deny-warnings .` checks all three packages, `idx/` too, in one go.
- Run the eight at once, each into a file of its own, and `wait` for each by its pid, which gives its
  status:

  ```sh
  one() {
      "$1" "$2" data/mnist "$3" > "target/$4.out"
      { echo "== $2"; sed 's/ train [0-9.]* s / /' "target/$4.out"; } > "target/$4.txt"
  }
  pids=
  for run in "1 linear 2" "2 mlp 1" "3 cnn 1" "4 resnet 1"; do
      set -- $run
      one target/t-mnist "$2" "$3" "t-$1" & pids="$pids $!"
      one rust/target/release/t-mnist-rs "$2" "$3" "rust-$1" & pids="$pids $!"
  done
  for p in $pids; do wait "$p"; done
  cat target/t-[1-4].txt > target/t.txt
  cat target/rust-[1-4].txt > target/rust.txt
  ```

  With this and the check above, `tests/run.sh` passed in 1 min 13 s, and, cut to `linear` and `mlp`,
  failed on the `panic`.
  The GPU's runs, further down, use the `runs` that this replaces, and go one at a time.
- There's then room for `linear`, `mlp` and `cnn` with no directory and no epochs, so their
  defaults: all eight runs took 61 s held to four cores (CI has four vCPUs), `resnet` still at one
  epoch. T and Rust gave the same bits, and the README's 92.00%, 97.68% and 98.07%.
  `tests/expected.txt` needs blessing.
- `timeout 20 target/t-mnist mlp data/mnist 1000 | head -1` should print a line, and prints none:
  into a pipe, the trainer writes nothing until it ends. Once it flushes each epoch's line, this
  takes 2 s, and is the test of it.
