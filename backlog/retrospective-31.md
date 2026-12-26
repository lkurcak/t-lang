[← Backlog](../BACKLOG.md)

# Retrospective 31, of steps 132 to 144

The last, retrospective 30, was on 11 December, at 0.139.2. Retrospectives 28, 29 and 30 came two
days apart, each after one to four steps. Since then there have been thirteen steps, 0.140.0 to
0.152.0, and none. A step's pull request used to put the next retrospective under Now. #227 was the
last that did, and nothing else asks for one. `CLAUDE.md` leaves to a retrospective what no single
step sees:

- what the steps' small slowdowns add up to, and what a refused program costs;
- `scripts/mutants.py`, over tens of thousands of programs;
- CI's times, and what CI caught that a local run didn't;
- `book/NEXT.md`, and whether the book's next edition goes under Now. It has eleven entries, from
  0.145.1 to 0.152.0, of chapters 3, 4, 6, 7, 9 and 10 and three of the appendices.

## Measured already

By the review of 26 December, at 9804c74 (0.152.0), against 0.139.4's release. It needn't be done
again unless `src/` has moved.

| best of 15, in turn (median), ms | 0.139.4 | 0.152.0 |
|---|---:|---:|
| `t check` of `fn main() {}` | 238 (242) | 238 (242) |
| `t check` of t-chess's `main.t` | 400 (406) | 393 (400) |
| `t check` of t-fmt's `main.t`, at c3c5e28 | 1193 (1207) | 1173 (1190) |
| `t build --emit-c` of `fn main() {}` | 250 (257) | 250 (256) |

- **Refused programs take longer.** `scripts/loops.py`'s 250 with seed 31 took 178 s where they
  took 167, on a busy machine. By CPU time, one refused went from 0.77 s to 1.42, and two more by
  a quarter to a half; the accepted ones timed are level. It's all 0.147.2's, which asks once more
  whether what failed is false (0.68 s on 0.147.1, 1.20 on 0.147.2). #314 measured it and took it,
  "half a second at worst", and says it's asked in walks that are thrown away too: those needn't.
- **Mutants**: 11,030, half of them of the tests added since, seeds 32 and 33. None broke a type as
  it ran, and none hung. One crashed `t`, which is on the backlog (`by` and a call that never
  returns). 110 are refused that weren't, and those read are what 0.145.1 and 0.145.2 meant to
  refuse: closures in closures.
- **The whole suite** passes: 471 tests, none ignored.

## Left to do

- The open questions first: what's going wrong, what's avoided, and whether the work keeps to the
  Decisions.
- Probes of what's new in the checker: `ends` (138), `by` (139), slice patterns (143). The crash
  above came from two features meeting, so mix them.
- More mutants, and CI's times (`scripts/ci_times.py`), which the review didn't take.
- The book: read `book/NEXT.md`, and put its next edition under Now or say why not yet.
- What brings the next one. A line in `CLAUDE.md` that the fifth step since the last puts it under
  Now would do, or a "From …" item that each retrospective leaves for the next.
