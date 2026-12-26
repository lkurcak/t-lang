[← Backlog](../BACKLOG.md)

# t-metal's stack, with nothing below it to stop it

Found by the review of t-metal, 26 Dec 2026, with t 0.152.0.

`boot/kernel.ld` puts the 256 KiB stack right above the heap, and the stack grows down. Since
0.145.3 (24 Dec), `docs/39-freestanding.md` says it's the platform's to see that a stack that runs
out stops the program, "by leaving nothing mapped below the stack, a page or more". t-metal has the
heap there.

Nothing the shell runs comes near it: `shell.txt`, the longest session, uses 1,360 bytes of it. But
safe T can recurse as deep as it likes, and how T fails on bare metal is part of what t-metal is
for. Tried in a copy, with a recursion whose frames are about 270 bytes in place of `exhaust`:

- 2,000 deep, 300 of the 1,000 values of a list near the heap's end changed, and the program went
  on.
- 48,000 deep, past the heap and the program itself, the machine hung with no message.

## A guard, tried

The CPU's physical memory protection (PMP) can refuse a range of addresses even in machine mode, if
its entry is locked. 17 lines, in the same copy:

- **kernel.ld**: 64 KiB aligned to 64 KiB, `_stack_guard`, between the heap and the stack, and a
  stack of 16 KiB for traps above it, `_trap_stack_top`.
- **start.S**, before `main`: `pmpaddr0` is `_stack_guard >> 2 | 0x1fff` (64 KiB, as NAPOT says it),
  `pmpcfg0` is `0x98` (locked, NAPOT, nothing allowed), and `mscratch` is `_trap_stack_top`.
- **start.S's `trap_vector`**: `csrrw sp, mscratch, sp` first, and again just before `mret`. Traps
  need a stack of their own, as the vector's first store would be to the one that ran out.

1,000, 48,000 and 126,000 deep, it then ended with `trap: cause 0x0000000000000007` (a store that
was refused) and exit 1. With `main.t` as it is, `tests/run.sh` passes with the same transcript,
with `-icount` too ([What t-metal's tests miss](t-metal-tests.md)).

What's left to do beside it:

- A command that recurses until the stack runs out, beside `exhaust` and `trap`, with a session of
  its own, so that the transcript holds it. The README counts the commands that stop the machine.
- `take` can say "stack overflow", as a hosted program does, where the cause is 7 or 5 and `mtval`,
  the address, is in the guard.
- clang 18, home-server's, ignores `-fstack-clash-protection` for riscv64 ("argument unused"), so a
  frame bigger than the guard could step over it: why the guard is more than the page docs/39 asks
  for. 64 KiB is more than any frame of today's. CI's clang is newer, and wasn't tried. It's a line
  for FRICTION.md.
