[← Backlog](../BACKLOG.md)

# t-life and t-maze stop when they're told to, however far behind

Found by the review of t-life, 26 Dec 2026. `raw.wait(deadline)` gave `false` without looking for a
key once `deadline` was past, so a frame of t-life's that took over 50 ms was the last to see a key,
Ctrl-C too, and t-maze's agent, "q: quit" on the screen, was stopped only by the end of its lessons.
Since 0.154.3 `wait` looks once, whatever the time. Both programs as they were, built with 0.154.2 and
with that:

| | 0.154.2 | 0.154.3 |
|---|---|---|
| t-life, `--engine one --size 4000x2000`, `q` | not in 12 s | 0.1 s |
| t-maze, `a`, then `q` as it learns | 36 s | 0.3 s |

## What's left

Once each is on 0.154.3, which `forge bump` moves it to:

- **t-life.** `play` adds 50 ms to its deadline for each frame, so once it has fallen behind it shows
  frames with no wait between them until it has caught up. It starts from now when it's behind. And a
  play in `tests/terminal.py` that can't keep up, a big `--size` with `--engine one`, stops at `q`.
- **t-maze.** `tests/terminal.py` presses `a` and waits for the lessons to end. Another play presses
  `q` while they go on, and stops within a few seconds.
