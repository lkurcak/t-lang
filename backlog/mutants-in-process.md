[← Backlog](../BACKLOG.md)

# Mutants by tokens, checked in one process

Tried by the review of T of 27 Dec 2026, on 0.152.4.

`scripts/mutants.py` changes a line or three of a program, and starts a `t` for each check, about 2,600 a
minute on the runner. It never writes `f` where `f()` was, a closure where a value was, or `(1 | 2)`
in a pattern.

Two files here do the other half:

- [`tokens.py`](mutants-in-process/tokens.py) puts a few tokens in parentheses, in a closure, in
  `Some(..)` or behind a `&`, takes a call's arguments away, or swaps names.
- [`bulk.rs`](mutants-in-process/bulk.rs), an example of the crate, checks a file of such programs on
  every core in one process, writes the C of those that check, formats them twice, and says which
  panicked.

The 60,000 of seed 1 take 23 seconds there. 1,855 check, 12 stop `t`, in four ways, and `t fmt`
refuses 3 more, for the parentheses of `|(n)| n`. In 430,000 or so they found [the coerced
lends](coerced-lends.md), a hole since 0.35.0 or before, [the closures over an
`impl`](closures-over-impl.md), and all of [the crashes](checker-crashes.md): none of which an earlier
review or retrospective had come upon.

Both are to go where they can be used: `bulk.rs` in `examples/`, where `cargo` builds it with the tests
and so keeps it compiling, `tokens.py` in `scripts/`, and a line in `CLAUDE.md`'s "The process, at each
retrospective", beside `mutants.py`'s. `chains.py`, of [the coerced lends](coerced-lends.md), reads what
`bulk.rs` says.
