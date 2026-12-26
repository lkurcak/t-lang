[← Backlog](../BACKLOG.md)

# t-nonograms' `keys` on a terminal smaller than its board

Found by the review of t-nonograms, 26 Dec 2026, playing the compiled game on a pseudo-terminal of
80 by 24, its output read by a small terminal emulator.

`keys` draws the whole board from the top left after each key, whatever the terminal's size: the
column clues, a rule, the rows, a rule, the numbers and a line of help. The five drawn puzzles fit,
the cat with no line to spare. Random ones mostly don't, from 15 by 15 on:

| `new N N`, 60 seeds each | too tall | too wide |
| --- | --- | --- |
| 12 | 0 | 0 |
| 14 | 18 | 0 |
| 15 | 59 | 0 |
| 16 to 18 | 60 | 0 |
| 20 | 60 | 21 |

- **Too tall**, the screen scrolls, and what goes off the top is the column clues, which nobody can
  play without. `new 20 20 7` loses nine lines, all eight of its clues' and the rule under them.
- **Too wide**, each row wraps. `new 30 30 7` scrolls 64 lines, and the cursor isn't on the screen.

`f`, `x` and `c` are no worse off: there the terminal scrolls back.

t-life and t-maze do the same with a board bigger than the terminal ([t-life's](t-life-terminal-fit.md),
[t-maze's](t-maze-terminal.md)).

## What to do

- `Stdout::size` says how big the terminal is. Draw the clues always, and of the cells as many rows
  and columns as fit, around the cursor. Or say how big a terminal the puzzle needs and stay at the
  commands. The session doing it chooses; the first lets a 30 by 30 be played.
- A play in `tests/terminal.py` of `new 20 20 7`: each frame is at most 24 lines, none wider than
  80, and its first is the column clues'.
