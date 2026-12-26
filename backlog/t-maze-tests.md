[← Backlog](../BACKLOG.md)

# What t-maze's tests miss

Found by the review of t-maze, 26 Dec 2026: t-maze was broken in 37 ways, each in a copy, and its
unit tests, its transcript (compiled), its lessons against `tests/learn.txt` and
`tests/terminal.py` were run on 0.152.0. They caught 12. The maze, the searches and the agent's
learning are well covered: all nine breaks there were caught. The other 25 pass everything, and
the code is right in each of them today.

## The game on a terminal: 22

`tests/terminal.py` takes the colors out of each frame and looks for a few words under the maze, so
no test sees the picture, or where you are. These pass:

- **The picture**: the way drawn in the floor's color, you in the wall's, nothing lit at all, a
  search with no edge, and colors that run on past a line's end, or are missing at its start.
- **The keys**: `b` and `d` swapped, up and down swapped, left doing nothing, and `h`, `j` and `k`
  doing nothing. Its first play types four steps and never looks at where they led.
- **A search** that doesn't spread, or in which `q` doesn't quit; and its way still shown after a
  step.
- **Out**, always "as quick as it gets"; and `n` giving the same maze again.
- **The size that fits**, a row too high or twice as wide: no play is without a size, as
  [t-maze on a terminal it doesn't fit](t-maze-terminal.md) says.
- **The agent**: walking from the start and not from where you are, learning anew at each `a`, not
  drawn as it walks, free to choose a wall, and `q` not quitting as it walks.

[picture.py](t-maze-tests/picture.py) catches all 22. It turns each frame's colors back into the
characters `draw.t`'s `text` writes, so what the game shows after `b` and `d` is compared with what
`maze 20 8 5` writes as text, which the transcript holds. It works out from the text where each key
leads and what it takes. Given `agent`, it plays the agent, on a second walk too.

- The game takes it 17 seconds, nearly all of it waiting, so its plays can run at once. The agent
  takes 26, where `terminal.py`'s own play of it takes about as long: one lesson can serve both.
- Twelve of the first and four of the second, run at once, all passed.
- What `terminal.py` has and this doesn't: the exit status, the other screen, the cursor and the
  terminal's settings after.

Put the two together in `tests/terminal.py`, and break a few of these again to see it fail.

## The command line: 3

- **`maze learn` ignoring its seed**: the one seed tested is 1, which is also what it takes when
  none is given. `tests/learn.txt` of another seed catches it.
- **`maze learn x`** taken as `maze learn`. No run has a line `learn` can't use: two in `main.run`,
  `maze learn x` and `maze learn 1 2 3`, take no time.
- **The size of the text with no size given**, 20 by 10. Its seed is a new one each time, so it
  can't go in the transcript; `tests/run.sh` can look at its first line.
