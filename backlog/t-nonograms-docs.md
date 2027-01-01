[← Backlog](../BACKLOG.md)

# t-nonograms' docs behind T

Found by the review of t-nonograms, 18 Dec 2026.

- **`t main.t` compiles.** The README's "Running it" says `t main.t` plays "interpreted" and
  `t build` is "much faster". `CLAUDE.md` says "The interpreter is slow for the solver (seconds
  for a 20x20); use `t build` to play big puzzles". FRICTION.md's "The interpreter is about a
  thousand times slower" times `t main.t`. Since 0.60.0 (step 44) `t main.t` compiles through C,
  as `t build` does, and `--interp` interprets. Its 4 s is checking and compiling: `new 20 20 7`
  then `solve` takes no time to measure. In `t run --interp` the same takes 56 s, where the README
  says "seconds" and FRICTION.md 11.
- **FRICTION.md's "Two-dimensional indexing".** It says `Board::get` reads past the edge as empty
  because "a `for` over a range tells the checker nothing of `x`". It does now. Tried in a copy,
  `Board::get` taking `x < width()` and `y < height()` (both made `#[measure]`) and calling
  `Grid::get`: `row`'s `x`, from `for x in 0..self.width()`, is proved. What fails is where one
  board's size isn't tied to another's or to the puzzle's: `show.t` and `solve::next_step` loop
  over `p.width` and read the board, `first_mistake` reads `solution` where only `board` bounds
  `x`, `row(y)` and `col(x)` take an unbounded `y` and `x`, and so does `toggle`, from `keys`'
  cursor; and `show::picture` loops to an `end` it found, at most the width, which nothing says.
  The entry could say so, and whether a `Game` whose board is its puzzle's size, said in its
  type, would let the quiet fallback go.
- **FRICTION.md's `into_ok`.** "it's `text.put(&n).into_ok()`": `into_ok` is gone from T, and the
  code writes `.unwrap()` (`main.t`'s `List`, `puzzles::describe`).
- **`CLAUDE.md`'s modules** leave out `keys`, what each key does, read by t-libs' `term`.
- **`.gitignore`** lists `tests/actual.txt`, which nothing has written since the transcript came
  (t-nonograms#121), and `main`, which isn't what `t build main.t` makes: that's named after the
  directory, `t-nonograms`.
- **A command's usage.** `x 9 9` and `c 9 9` say "Write it as `f ROW COL, ...`", and `play` alone
  says "Write it as `play N, or play NAME`", with the "or" in the backticks. `main.run` has both.
- **`keys` clears a cell with `.` too**, which neither `help` nor the README says.
- **British spelling, where the owner asks for American:** "labelled" in FRICTION.md and
  "colours" in `tests/terminal.py`. The third T repo the reviews found it in, after t-maze and
  t-life (their smaller ones): a forge check.

## Since: found by the review of 26 Dec 2026

- **The README's "It needs `t` 0.140.0 or later, for its transcript".** It needs 0.151.0: since
  t-nonograms#134, `obey` in `main.t` has a slice pattern, `[first, args @ ..]`, which is a syntax
  error to 0.150.0. The four other READMEs that name a least `t` (tcalc's, t-chess', t-life's and
  t-aoc26's) still check with the one they name.
- **`t run --interp` is quicker**: 19 s for `new 20 20 7` then `solve`, on 0.152.0, where it took
  56 on 0.143.0. Still not the README's "seconds" beside `t build`'s milliseconds, nor FRICTION.md's
  11.
- **FRICTION.md's "(No match guards in T, so `Load` checks `args.first()` inside its arm: fine.)"** T
  has them since step 129.
