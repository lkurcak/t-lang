[← Backlog](../BACKLOG.md)

# Two lines that end tcalc's session

Found by the reviews of tcalc, 18 and 26 Dec 2026, on t 0.152.0. tcalc's scope says a bad line gets
an error with where it is, and tcalc "goes on with the next line, rather than stopping". Two kinds
of line stop it, compiled:

- **One that isn't UTF-8.** `printf '1+1\n\xff\n2+2\n' | t main.t` says "error: stream did not
  contain valid UTF-8" and exits 1, and `2+2` is never read.
- **One nested too deep.** 11,200 `(`s, closed or not, or 32,800 `-`s, or as many `1+`s, say
  "runtime error: stack overflow" and exit 1 (with a stack of 8 MiB, Linux's default). The parser
  calls itself for each `(` and `-`, and `eval` for each level of the tree, which `1+1+1+…` makes
  one deeper with each `+`, though the parser reads it in a loop.

The second is an entry for FRICTION.md, which has none: no effect says that a function may run out of
stack (`docs/33-c-backend.md`, C5 and B7), so an `eval` that says `with {}` can still end the
program.

## What was tried

Both in a copy that passes `tests/run.sh`, and that reads `2+2` after either line:

- `session` matches what `read_line` gives. It has read the whole line when it gives an error whose
  `kind()` is `ErrorKind::InvalidData`, so `session` can say "the line isn't UTF-8" and go on; any
  other error it returns, as now. The transcript can hold neither line well, so the test is one in
  memory, as `a_session_reads_as_at_a_terminal` is.
- `Parser` counts down from 1,000 in `bump`, and at 0 gives an error of its own, `What::TooLong`, at
  the token it's at. A tree is no deeper than its line has tokens, so the one count is enough for
  the parser and for `eval`. A line of 400,000 bytes gets the error, and 499 `(`s around a 1 still
  give 1.
