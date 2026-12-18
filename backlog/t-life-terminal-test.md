[← Backlog](../BACKLOG.md)

# t-life's terminal test checks the count, not the boards

Found by the review of t-life, 18 Dec 2026.

`tests/terminal.py` plays each engine on a pseudo-terminal, and checks the frames' layout and the
generation each says it shows. It never looks at the cells:

- It names no `--seed`, so each engine plays a board of its own, and nothing compares what the
  three draw. The transcript compares them, but through `advance` alone: on a terminal, `play`
  drives them, and `Engine::load` is reached only there.
- "it started again" is `gens[-1] < max(gens)`. `play` sets the count to 0 itself after it calls
  `engine.load`, whatever `load` does. In a copy, with both `Pool::load` and `Local::load` loading
  nothing, `tests/terminal.py` still says "terminal ok".

Today the engines draw the same: with `--seed 4 --size 40x20`, pausing, `r` and `n`, all three
draw the same board after the restart.

## What to do

- Play each engine with the same `--seed` and `--size`, and check that frames of the same
  generation show the same board, before `r` and after it.
- Check that the first frame's board is what `life --seed S --size WxH --gens 1` writes as text,
  two rows to a line, so the terminal and the transcript agree.
- Check that the board after `r` isn't the one before it.
- Break `Pool::load` in a copy, as above, and see the test fail.
