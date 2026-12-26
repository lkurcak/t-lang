[← Backlog](../BACKLOG.md)

# What t-libs' `regex`'s tests miss

Found by the review of t-libs, 26 Dec 2026: `regex` was broken in 20 ways, each in a copy, and its
17 tests run on 0.152.0. Eleven were caught, one of them by the checker. Nine weren't, and
`differential.py`, 3,000 cases on each of those, caught none either. Five of the nine change at most
how fast it is. The other four:

- **A run of more than 64 chars taken for the whole pattern** (`whole = false` left out where
  `runs` in `literal.t` cuts a run to `LONGEST`): `a{70}` written out would match 64 `a`s. No
  pattern in either test is that long. The code is right today.
- **`ignore_case` left out of the fingerprint**: a `Cache` asked for `ab+`, then for `ab+` in
  either case, would search with the first's DFA. No test uses one pattern both ways with one cache.
- **The capacity ignored** (`with_capacity(n)` always 4 MB): nothing checks that a `Cache` keeps to
  what it's given.
- **`^` left as it is in the reversed program**, where it should be `$`: the reverse search then
  finds no start, and `dfa::find` falls back to the VM, which answers right: `^[a-z]+[0-9]` over 2 MB
  took 93 ms where it takes 5. So no bug in the reverse search that loses a match can fail a test
  from outside. One inside the package, of `Dfa::reverse`, would see it.

## The differential test, where it can run

`CLAUDE.md` says a change to `regex` runs `differential.py` before it merges. Nothing makes it: two
changes since (t-libs#159 to the VM and its cache, t-libs#166 to a class's ranges) say only that
`tests/run.sh` passed, and twelve releases of `t` have come in. The review ran 20,000 cases on
0.152.0, seeds 101 to 104, and none differs from Rust's.

`tests/run.sh` could run it where `cargo` is, which GitHub's runner has: 3 seconds to build the
oracle and 8 for 2,000 cases. A seed that's always the same keeps a failure from coming and going;
the long runs, with others, stay by hand.
