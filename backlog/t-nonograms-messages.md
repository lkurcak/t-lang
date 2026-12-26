[← Backlog](../BACKLOG.md)

# What t-nonograms says that isn't so

Found by the review of t-nonograms, 26 Dec 2026, on t 0.152.0.

- **`solve` with no answer from where you are** says "From where you are there's none; try `undo`.",
  and `undo` then says "That puzzle is over; `play` or `new` starts another." `run`'s `Solve`
  (`main.t`) sets `game.over` before it looks. So it is after "The solver gave up on it.", which
  shows no answer either. It takes a puzzle with no single solution:

  ```text
  > load
  rows> 1, 1
  cols> 1, 1
  > f 1 1-2
  > solve
  > undo
  ```

  `game.over = true` in the two arms that show an answer, and not before the `match`, fixes it.
  Tried in a copy: `undo` takes the move back, and the tests pass. These lines go in the
  transcript.
- **"The solver gave up on this puzzle, so there are no hints."** (`start`) There are: `hint` goes a
  line at a time, and gave a cell in each of the three puzzles of [the solver's
  item](t-nonograms-solver.md) it gives up on. What there isn't is `check`, or a `hint` that says
  where a mistake is.
- **`hint` with a mistake on the board** says "No row or column says anything more on its own;
  something must be guessed." In the puzzle above, `f 1 1-2` and then `hint` three times: row 1 has
  two cells filled where its clue is 1. `solve::next_step` passes over a line that's a
  `Contradiction`, where it could name it. With one solution, `first_mistake` finds it first.
- **`new 6 4 1x`** plays a random puzzle, another each time, with no word that `1x` isn't a seed.
- **A puzzle with no filled cell** is solved before it starts, and nobody says so until the next
  move: `new 1 1 1`, or `load` of an empty file, which is a puzzle of one cell with the clue 0.
