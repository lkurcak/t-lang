[← Backlog](../BACKLOG.md)

# t-life's pool keeps its cores busy on a terminal

Found by the review of t-life, 18 Dec 2026, playing the compiled program (`t` 0.143.0) on an 80
by 24 pseudo-terminal for 4.5 s at a time, and taking the CPU time it used:

| engine | paused | running |
|---|---:|---:|
| `one` | 0.01 s | 0.01 s |
| `spawn` | 0.04 s | 0.24 s |
| `pool`, the default: 46 threads, a band a row | 75.2 s | 73.6 s |
| `pool --threads 4` | 18.6 s | 18.0 s |
| `pool --threads 1` | 4.7 s | 4.5 s |

The machine runs 64 threads at once, and its container allows 16 cores' time, which the default
pool takes whole. On the owner's PC, with 32 hardware threads, `life` on a terminal would keep all
of them busy, paused or not.

Between frames, 50 ms, and all the time while paused, each of the pool's threads waits at
`Shared.all`, a `core::sync::Barrier`. That spins: it calls `spin`, a `sched_yield` on the hosted
target, again and again. Its doc says it's "for threads that each have a core, and work in short
rounds". The owner, meanwhile, waits for a key in `raw.wait`, sleeping. A terminal's board is
small: one thread works out 80 by 46 cells in microseconds.

FRICTION.md's "Waiting means spinning" measured the bench, where the threads work all the time.
The terminal isn't in it.

## What to do

- On a terminal, `spawn` by default: its threads live only while a generation is worked out. The
  pool stays the default for text and the bench. Update the README's "`pool` (the default)",
  and `tests/terminal.py` still plays all three.
- A line in FRICTION.md: what spinning costs a program that waits for people, with the table
  above. It's evidence for "Sleeping" in t-lang's `docs/75-waiting-and-copying.md` (no `Condvar`,
  no parking, no barrier that sleeps). That's a step t-lang plans, not this item.
