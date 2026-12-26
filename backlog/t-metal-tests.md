[← Backlog](../BACKLOG.md)

# What t-metal's tests miss

Found by the review of t-metal, 26 Dec 2026, with t 0.152.0: about 70 ways to break it, each in a
copy, and `tests/run.sh` on each. The commands are well covered, and so is most of the allocator, by
`mem`'s exact numbers. What passes and shouldn't:

- **The trap vector.** With `ld ra, 0(sp)` taken out of start.S, every interrupt leaves another `ra`
  in the code it interrupted, and the tests passed in four runs of four. Without `ld a2, 48(sp)`
  they passed in two of three. The sessions end so soon that few interrupts come, and not at the
  same places twice. (The timer's way through `trap` changes only `a0` to `a2`, and the call `ra`,
  so leaving out the other registers breaks nothing yet, and no test can show it.)
- **The allocator's sizes.** With `class_of` giving blocks up to 8 bytes too small, the transcript
  is the same: nothing the sessions make has such a size.
- **The carriage returns.** `run.sh` takes every `\r` out before it compares, so with `put_text`
  writing none, which on a terminal is a staircase, it passes.
- **The line editor**, in `shell/tests.t`: a `~` that can't be typed, and a sequence that `~`
  doesn't end, as Delete's `ESC [3~` does, so that it takes in what's typed next.
- Smaller: `del`'s usage said as `get`'s, and `primes` listing up to 25, or 100, rather than 30.

The timer's are in [t-metal's timer, which nothing checks](t-metal-timer.md).

## What would catch them

- **QEMU's `-icount shift=10,sleep=off`**, for each session. The machine's clock then counts
  instructions, 1,024 ns each, so a tick is about 10,000 instructions, and a session goes the same
  way each time the same kernel runs it. The transcript is the one there is now, `shell.txt` takes
  0.1 s, and the kernels without `ra` and without `a2` both fail. Run the sessions both ways: by the
  host's clock is how the kernel is used.
- **[alloc.c](t-metal-tests/alloc.c)**, a test of `platform.c` on its own, built for this machine: a
  random 300,000 allocs, resizes and frees beside a model of them, in 0.1 s, then `memmove` and
  `memcmp`, which nothing on the kernel calls. It fails on 12 broken allocators, the one above among
  them, and passes on today's. How to build it is at its top; it goes in t-metal's `tests/`, run by
  `run.sh`.
- **The returns**: every line of `build/raw.txt` ends in `\r\n` today, which `run` can check before
  it takes them out.
- **The editor**: `writes("echo a~\u{1b}[3~b\n", "echo a~b\na~b\n> ")` in `edits` fails with each of
  the two.
