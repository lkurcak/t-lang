[← Backlog](../BACKLOG.md)

# `Raw::wait` misses a key once its deadline is past

Found by the review of t-life, 26 Dec 2026, playing the compiled programs on a pseudo-terminal,
with t 0.152.0.

`raw.wait(deadline)` gives `false` without looking for a key when `deadline` is already past,
unless one was read into the buffer before. Its doc says "`true` if there's one to read". Both
versions look at the clock first and `poll` after: `t_stdin_wait` (`src/cgen/hosted.h`) and
`raw::wait` (`src/lib.rs`).

What comes of it:

- **t-life can't be stopped when a frame takes longer than its 50 ms.** `play` adds 50 ms to its
  deadline for each frame, so the deadline falls behind, and no key is seen again: not `-`, not
  space, not `q`, and not Ctrl-C, which is a key in raw mode. Only a `kill` from elsewhere ends it.
  - On 80 by 24, `life --engine spawn` and `+` pressed five times does it, on a machine that runs
    64 threads at once. With `--threads 16` it keeps up, and `q` stops it.
  - So does a big board: `--size 4000x2000` with the pool, or `--size 2000x600 --engine one` and
    `+` four times.
- **t-maze's agent can't be stopped while it learns.** The screen says "q: quit", and `learn`
  (`play.t`) looks with `raw.wait(clock.now())`, a deadline that's past by the time it's looked at.
  `q` was answered 23.5 s later, once all 3,000 lessons were over.

With one change to the C that `t build --emit-c` writes, a `poll` of 0 ms when the deadline is
past, `q` stops t-life at once in both cases, and t-maze in 1.3 s, at the next 50 lessons.

## What to do

In T:

- Look once, whatever the time: `poll` with 0 when the deadline is past, and give `false` only if
  that finds nothing. In both versions, and in the doc of `Raw::wait` and "Waiting for a key, or a
  deadline" in `docs/49-time-entropy-terminal.md`: a key that's there is seen, however late.
- A test in `tests/terminal.rs`, of both: type a key, let it arrive, and `raw.wait` of a moment
  that's past gives `true`.

In t-life, once it's on that release:

- `play` starts from now when it has fallen behind. As it is, it then shows frames with no wait
  between them until it has caught up. In a copy, `next = now + 1 ms` where `next` was past did
  that, and got the keys through without the change in T.
- A play in `tests/terminal.py` that can't keep up, a big `--size` with `--engine one`, stops at
  `q`.

In t-maze, `tests/terminal.py` presses `a` and waits for the lessons to end. Another play presses
`q` while they go on, and stops within a few seconds.
