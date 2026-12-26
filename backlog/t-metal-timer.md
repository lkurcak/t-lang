[← Backlog](../BACKLOG.md)

# t-metal's timer, which nothing checks

Found by the review of t-metal, 18 Dec 2026.

The timer is one of the kernel's three devices, and the one with an interrupt, but nothing checks
what it does. `tests/run.sh` rewrites every `uptime` line of the transcript to `up N ms, M timer
interrupts`, as the numbers differ from run to run. The shell's tests run on `Fake`, a machine of
their own.

Tried in a copy with t 0.143.0: with `timer::interrupt` counting nothing, `sleep` giving back at
once and `uptime_ms` in seconds, `tests/run.sh` passes. Only a timer that never interrupts is
caught, as `sleep 50` then waits for the 60 s timeout.

- **The transcript.** `tests/sessions/shell.txt` types `uptime`, `sleep 50`, `uptime`. Before it
  blanks them, `run.sh` can check what holds on any run: the second `uptime` is at least 50 ms after
  the first, with at least 5 more interrupts (`sleep` waits whole ticks, and one more), and the
  interrupts are about a tenth of the milliseconds (`HZ` is 100). A line of the transcript says the
  check passed, so `expected.txt` holds it too.
- **The kernel's one unit test.** `trap::a_cause_is_sixteen_digits` formats `TIMER` with its own
  copy of `{:016x}`. It tests T's formatting, not `take`, whose message the trap session checks
  already. What the hosted target can test is `sleep`'s arithmetic, the ticks it waits for `ms`, as
  a function of its own: 0, 10 and 25 ms wait 1, 2 and 4 ticks. FRICTION.md's second entry says the
  kernel's modules have no tests. With that test, it can say which one they have.

Added on 26 Dec 2026: with QEMU's `-icount shift=10,sleep=off` ([What t-metal's tests
miss](t-metal-tests.md)), the two `uptime`s are 21 ms with 2 interrupts and 83 ms with 8, the same
in each run of one kernel, so a busy machine can't fail the check. The numbers still change with
each `t`, as the instructions do, so they stay blanked. On 0.152.0 a timer at 50 Hz passes
`tests/run.sh` too.
