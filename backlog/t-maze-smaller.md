[← Backlog](../BACKLOG.md)

# Smaller ones in t-maze

Found by the review of t-maze, 18 Dec 2026.

- **The limit on a walk's steps, spelled four ways.** `learn.t`'s `LIMIT` is 4 a square, as
  `walk.steps / LIMIT >= walk.maze.squares()`. `trial.t`'s is 10, and its `done` multiplies by
  the trials' `WIDTH * HEIGHT`, not by the walk's own maze. `trial::a_hand_on_the_wall_gets_out`
  walks mazes of five other sizes with it. The game's walk (`agent::walk`) divides by
  `trial::LIMIT` and its own maze's squares. `teach` writes it out once more for its message.
  The fix is one way to say it, such as a method of `Walk` given the steps a square.
- **`around` twice.** `maze.t`'s and `agent.t`'s give the same range at `VIEW` 1, `agent.t`'s
  with more said of it.
- **British spelling, where the owner asks for American.** "colour" 20 times: 17 in `draw.t`
  (its `colour` parameter and function among them), and once each in the README, `CLAUDE.md` and
  `tests/terminal.py`. "neighbours" twice in `maze.t`. t-chess's `rules.t` and t-libs' `term`
  say "colour" too, so a forge check could catch it.
- **`main.t`'s doc is the game of two searches.** It names neither `a` nor `maze learn`.
  `CLAUDE.md` calls `main.t` "the command line, and text output when it isn't on a terminal",
  and leaves out `teach`, which is `maze learn`.
