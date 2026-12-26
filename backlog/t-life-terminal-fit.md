[← Backlog](../BACKLOG.md)

# t-life on a terminal smaller than its board

Found by the review of t-life, 18 Dec 2026, playing the compiled program on a pseudo-terminal.

With no `--size`, `play::fit` makes the board fill the terminal, and each frame fits. With a
`--size`, `draw` writes the whole board whatever the terminal's size:

- `life --size 200x100` on 80 by 24 draws frames of 51 lines, each 200 characters wide. Each line
  wraps, the screen scrolls each frame, and the board can't be read.
- The status line is cut at the board's width (`line.truncate(w)`), not the terminal's, so on a
  board wider than the terminal it wraps too. On a narrower one, most of it is lost: `--size 20x10`
  on 80 by 24 says "gen 1  pop 52  B3/S2", with no "paused" and none of the keys.
- The terminal's size is read once, at the start. A terminal made smaller while it plays does
  the same.

`tests/terminal.py` plays only the size that fills 80 by 24.

t-maze does the same with a size bigger than the terminal (the item "t-maze on a terminal it
doesn't fit"). If its fix goes into t-libs' `term`, use that here.

## What to do

- Draw what fits: the board's top left corner, as many columns as the terminal has and two rows
  of cells to each line but the last, and the status line cut at the terminal's width. Or refuse
  a size that doesn't fit, as a terminal too small is refused today. The session doing it
  chooses; the first lets a big board be watched in part.
- A play in `tests/terminal.py` with a `--size` bigger than 80 by 24, checking that each frame is
  24 lines, none wider than 80.
