[← Backlog](../BACKLOG.md)

# tcalc at the least `i64`, and after a tab

Found by the review of tcalc, 18 Dec 2026, with t 0.143.0. Its scope promises an error for each
kind of bad input, "with where it is". Three kinds of line get the wrong one, and no test has
any of them:

- **`m % -1` says overflow.** With `m = -9223372036854775807 - 1`, the least `i64`, `m % -1`
  says "overflow: the value doesn't fit in an `i64`", but the remainder is 0, which fits.
  `checked_rem` gives `None` there, as Rust's does, because `m / -1` overflows, and `eval` reads
  every `None` of a `/` or `%` by something other than 0 as the value overflowing. `m / -1` and
  `-m` are right to say it. Either `%` by `-1` gives 0, as the README's "`/` and `%` round
  towards zero" has it, or FRICTION.md says why it doesn't. Whether `checked_rem` should give
  `None` where the remainder fits may be an entry of its own there (unsure).
- **The least `i64` can't be typed.** tcalc prints `m = -9223372036854775808`, and
  `-9223372036854775808` typed back says overflow at its digits: the tokenizer reads
  `9223372036854775808` as an `i64` before the `-` is applied. Rust takes a `-` before a literal
  as part of it. Here the tokenizer could keep the digits as a `u64`, and the parser make
  `-9223372036854775808` the least `i64`, and any other number past the greatest the overflow
  it is now.
- **A `^` after a tab is in the wrong column.** `report` puts a space for each character before
  the error, a tab too, and a terminal draws a tab to the next multiple of 8. For `\t1 +` the
  `^` is at column 6, where the line ends at 11; for `1\t+ 2 $` it's under the `+`, not the `$`
  (drawn by `expand`). A tab in the `^`'s line for each tab in the line puts it right, as the
  prompt and that line's indent are both two wide. No other character before an error needs
  this: they're all ASCII, as the first that isn't is the error. So `report` needs no `split_at`,
  no `expect` and no count of characters either. Tried on 26 Dec, with every line above drawn right:
  `for (c, _) in line.chars().zip(0..e.at) { out.push(if c == '\t' { '\t' } else { ' ' }); }`.

## The tests

Each of these goes in `tests/input.txt`, and `t test --bless main.t` writes what it gives into
`main.run`.

The five `#[test]`s that call `answers` check 22 lines, and 21 of them are in `main.run`, with
the same answers. The 22nd is `x` after `x = 1 / 0` where no `x` is bound, which `main.run`
checks where one is (it stays `-4`). So each message is written twice, once blessed and once by
hand. They can go, with `answers`, once the transcript has the lines of
[What tcalc's tests miss](tcalc-tests.md). `a_session_reads_as_at_a_terminal` stays: it's the only
test of a last line with no line break.
