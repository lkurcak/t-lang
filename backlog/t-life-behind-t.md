[← Backlog](../BACKLOG.md)

# t-life behind T

Found by the review of t-life, 26 Dec 2026. The code is mostly as it was written on t 0.88.0, with
the workarounds of the time. All of this was tried in a copy on 0.152.0: it checks with
`--deny-warnings`, passes `t test`, is 28 lines shorter, and is as quick (600 generations of 512 by
512: `one` 386 ms and the pool of 8 threads 53, before and after).

- **14 of its 17 loops that count by hand are `for`s**, with no `invariant`:
  - `board.t`'s four, `x in 0..w` in `next_row` among them, `engine.t`'s and `rule.t`'s;
  - `pool.t`'s `r in 1..=self.rows`, three times, and the ones in `edges` and `work`;
  - `play.t`'s `x in 0..w` and `y in (0..h).step_by(2)`, and `spawn::step`'s `i in 0..n`.
- **Three stay `while`s**: `advance` in `main.t`, `rows_of` in `spawn.t`, which walk two things at
  once, and the loop in `pool::run` that starts the threads. That one is a gap of T's, an item of
  its own in the backlog: `q + 1` isn't proved in a `for`. It goes in FRICTION.md.
- **`drawn` in `board.t` checks `h == 0` for nothing.** FRICTION.md's "Small things" says
  `rows.first()?` doesn't tell the checker that `rows.len() >= 1`. Since 0.145.0 it does.
- **A `min` written out three times**, in `spawn::step`, `pool::run` and `pool.t`'s `copy`: once
  there's one that says its bounds, the item on `core::cmp::min`.
