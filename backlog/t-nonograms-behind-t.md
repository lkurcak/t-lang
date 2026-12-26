[← Backlog](../BACKLOG.md)

# t-nonograms behind T

Found by the review of t-nonograms, 26 Dec 2026. The modules are mostly as they were written on t
0.55.0 to 0.65.0. All of this was tried in a copy on 0.152.0: it's 158 lines shorter (202 out, 44
in), checks with `--deny-warnings`, passes `t test`, `--interp` and `tests/terminal.py`, and solves
five of [the solver's puzzles](t-nonograms-solver.md) to the same answers in the same time.

- **Counts kept by hand are `enumerate`s**: `put_row`, `put_col` and `first_unknown` in `board.t`,
  `draw` and `named` in `puzzles.t`, `mark_changes` in `solve.t` (of a `zip`), and the last loop of
  `line::solve`, over `line.iter_mut()`.
- **Lists filled by a loop** are `List::filled`: `reach` and `can_empty` in `line.t`, and `solve.t`'s
  `all`, which goes. `can_empty[i] = true` is proved, so `line.t`'s `set` goes too.
- **`collect` and `join`**: `parse::words`, `main`'s `first`, `show::clue`, and the tests' `clue_text`.
  `parse::joined` goes.
- **`core::cmp::max`** in `largest_clue` (over `rows` and then `cols`, a `chain`), and three times in
  `show::board_at`.
- **`core::fmt::pad`** in `show::number`, and an `f".."` in `puzzles::describe`, which can give back
  its `String`.
- **`Option`'s methods**: `copied().unwrap_or(0)` in `line::block`, `map_or` in `Puzzle::row` and
  `col`.
- **What nothing reaches**: `line::solve`'s second `Contradiction`, in its last loop. Once `fwd` says
  the blocks can be placed, every cell is in one or between two. A port of it to Python never got
  there, in all 93,642 cases of a line of up to 7 cells. And `draw` fills out rows shorter than the
  longest, where every picture's are of one length.
