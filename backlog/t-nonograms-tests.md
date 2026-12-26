[← Backlog](../BACKLOG.md)

# What t-nonograms' tests miss

Found by the reviews of t-nonograms, 18 and 26 Dec 2026. On t 0.152.0 it was broken in 54 ways, each
in a copy, and its unit tests, its transcript (compiled) and `tests/terminal.py` were run. They
caught five. Three of the other 49 change nothing a player reads. The code is right in all of them
today.

- **`keys`** (`keys.t`, `main.t`): `tests/terminal.py` presses only the arrows and their letters, `f`,
  space and Escape. So `x`, `c`, `.`, `u`, `q` and Ctrl-C can each do something else, the cursor can
  leave the board or not be drawn, and `f` on a filled cell can leave it filled.
- **A board ten cells wide or more** (`show.t`) is never compared: the transcript's widest is 9. With
  every number taken for one digit wide, the columns no longer line up, and it passes.
- **Where a mistake is**: `check` and `hint` are only shown one at row 1, column 1, so the width and
  the height, or the row and the column, can be swapped.
- **A column's `hint`**: with `next_step` never looking at the columns, it passes.
- **A random puzzle can be solved a line at a time**, as the README says. Nothing checks it.
- **`solve` from where you are**, in a puzzle with more than one solution.
- **The command line**, `nonograms play 3`, which `main.t`'s doc and FRICTION.md give as the example.
- `undo` with nothing to undo, `play 0`, `new 0 3`, `new 31 3`, `new`'s and `play`'s usage, `hint`
  with nothing to say, `check` with no single solution, and the short names `h`, `?`, `p`, `k`,
  `exit`, `fill`, `cross` and `clear`.
- **The line solver** (`line.t`), in one way: a block let end just before a filled cell, in `fwd`.
  `..#.` with the clue `1 1` is `#x#x`.

[tests.patch](t-nonograms-tests/tests.patch) has a test for each, made on t-nonograms' `f2571f9`:
three unit tests or lines of one, a second transcript input, and three plays of `keys`. `git apply`
it, then `t test --bless main.t` writes what the new runs print; read that before committing it. With
it the tests catch 50 of the 54. The one left that a player would see is the solver's `BUDGET`, made
20, which [its item](t-nonograms-solver.md) changes.

It also has `terminal.py` write a play's keys all at once, not one every 0.2 seconds, so with three
more plays it takes 8 seconds, where it took 10.5.
