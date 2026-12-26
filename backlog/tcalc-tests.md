[← Backlog](../BACKLOG.md)

# What tcalc's tests miss

Found by the review of tcalc, 26 Dec 2026. On t 0.152.0 tcalc was broken in 29 ways, each in a copy,
and `t test` caught 8. Of the other 21, 17 are a wrong answer or a wrong message to a line anyone
could type. tcalc is right in all 17 today. They pass with:

- **An unexpected token's name**, for all but `)`, `=` and a name: "unexpected `x`" for a `+`, `*`,
  `/`, `%`, `(` or number.
- **Letters**: a name with a capital in it, or at its start, or a `_` at its start, can be refused.
  A tab between tokens can be too.
- **Overflow**: `*` and unary `-` can wrap in place of saying it, `m / -1` of the least `i64` can
  say "division by zero", and `9223372036854775808` can be read as the least.
- **Where an error is**: a unary `-`'s overflow can be put at what follows it, and of two errors in
  a line the right-hand one can be told first.
- `x)` can be taken for the start of a binding, as `x =` is.

[tests.patch](tcalc-tests/tests.patch) adds 18 lines to `tests/input.txt`, and what they give to
`main.run`, made on tcalc's `cd3a222`: `git apply` it. With it the tests catch all 17, and the 8.
They still do with the five `#[test]`s that call `answers` taken out, 57 lines that repeat the
transcript (`tcalc-edges.md`, The tests), so take those out in the same change.

The four that are left:

- two change nothing: a `-` is never unexpected, as it's a unary one wherever it isn't a binary one,
  so `push_tok`'s arm for it is never reached; and what's before an error is all ASCII, so its bytes
  are as many as its characters;
- echoing at a terminal what's typed there needs a terminal to test, which a transcript hasn't;
- and stopping at a line of 100 bytes or more, which the test of
  [a line nested too deep](tcalc-ends.md) would catch.
