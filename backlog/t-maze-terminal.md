[← Backlog](../BACKLOG.md)

# t-maze on a terminal it doesn't fit

Found by the review of t-maze, 18 Dec 2026, running the compiled game on a pseudo-terminal and
playing its output through a small terminal emulator.

The game draws each frame from the top left: the maze, then a status line and the help. A line
wider than the terminal wraps, and a line past the bottom scrolls the whole screen:

- **No size, 70 columns by 25 rows.** `fit` (`play.t`) leaves two lines under the maze. The help
  line is 74 characters, so on 70 columns it wraps to a third line. With an odd number of rows,
  that line is past the bottom. The screen scrolls a line each frame, so the maze's top wall is
  never seen. With an even number of rows, there's a line to spare. The status line can do it
  too: "The agent got out in 1234 steps, taking 2345; the quickest way from here takes 123." is
  83 characters.
- **A size bigger than the terminal.** `maze 40 15 7` on 80 by 24 draws lines of 162
  characters, each wrapped, and scrolls 71 lines. The maze can't be read.
- **`maze 0 4` on a terminal** says "The terminal's too small for a maze", where text output says
  "A maze has at least one square each way".

`tests/terminal.py` names a size each time (`12 6 42`, `2 1 3`), on 80 by 24. So no test plays
`fit`, the size you get when you just run `maze`.

- Keep every line within the terminal's width: cut the status and the help, or have `fit` leave
  room for them wrapped.
- A size that doesn't fit: refuse it, as `maze 0 4` is refused, or play as big as fits and say
  so.
- `maze 0 4` on a terminal says what text output says.
- A play with no size, on a terminal narrower than the help and with an odd number of rows,
  checking that each frame's first line is the top wall.

## Since: found by the review of 26 Dec 2026

- **A size too big to count** ends the game at once, with no word and status 0: `maze 9999999999
  9999999999` on a terminal, as `play` returns when `Maze::new` gives `None`. Text output says "That
  maze is too big."
- [picture.py](t-maze-tests/picture.py) plays `maze` with no size on three terminals, 80 columns
  wide or more, and checks that the maze fills each and no more. A narrower one goes there.
