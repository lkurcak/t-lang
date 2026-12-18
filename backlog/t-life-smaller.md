[← Backlog](../BACKLOG.md)

# Smaller ones in t-life

Found by the review of t-life, 18 Dec 2026.

- **`CLAUDE.md` lists a `sync` module.** It names "`sync` (a barrier from atomics)". `sync.t` went
  in t 0.90.0, when `core::sync::Barrier` came (FRICTION.md says so).
- **`CLAUDE.md`'s ThreadSanitizer line.** It says to build with `T_LANG_CFLAGS=-fsanitize=thread`
  and run the engines, "clean as of 0.88.0". `t test` uses those flags too, so
  `T_LANG_CFLAGS=-fsanitize=thread t test main.t` runs the transcript, every engine at 1, 3, 7
  and 16 threads, in 3 s. Where clang has no ThreadSanitizer runtime, as in the runner's
  container, it also needs `CC=gcc`. Run that way, it's clean on 0.143.0.
- **`play`'s doc** says the engine works out "boards as big as `width` by `height`", but `play`
  has no `width` and no `height`.
- **The status line says the threads asked for.** On a terminal that gives a board 46 rows high,
  it says "pool of 64" while the pool runs 46 threads, one for each row: `about` gives
  `asked.threads`, not how many the engine started.
- **The bench writes an error to stdout.** `life --bench --size 0x4` writes "The board must be at
  least one cell each way." to stdout. Without `--bench`, the same error goes to stderr.
- **The README says text comes "when its output isn't a terminal".** It also comes when its input
  isn't one (`main.t` asks both).
- **British spelling, where the owner asks for American.** "neighbour" 11 times (`pool.t`,
  `rule.t`, the README), "colours" in `tests/terminal.py` and "labelled" in FRICTION.md. t-maze's
  review found the same: it's a forge check.
- **A command line it can't use exits 0**, after the usage line on stderr, as t-maze's, t-mnist's
  and t-fmt's do. Today `main` can exit 1 only by giving back an `Error`, which prints a runtime
  error. Once the first part of "A grep of T's" gives `main` an exit status, exit 2, as a grep
  will, and the other three the same.
