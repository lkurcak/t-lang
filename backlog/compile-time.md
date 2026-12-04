# Compile time

Baseline (2026-11-22, `t` 0.106.0), check and build times:

| program | lines | check | build |
|---|---|---|---|
| tcalc | 566 | 0.20 s | 0.86 s |
| t-chess | 946 | 0.43 s | 1.20 s |
| t-maze | 1052 | 0.66 s | 1.78 s |
| t-life | 1163 | 0.40 s | 1.60 s |
| t-nonograms | 1798 | 0.67 s | 2.17 s |
| t-fmt (0.107.3) | ~9.6k | 6.2 s | 18 s |

That's ≈2–3k lines/s checked; a build spends about half its time on C generation and half
in `cc`. Estimated (not measured): 10–30× slower per line than `cargo check`.

Step 119 (0.127.0) checks a package's bodies at once, which took t-fmt's check from 6.4 s to
1.5 and a build of `fn main() {}` from 1.10 s to 0.50 (`docs/119-parallel-bodies.md`). What's
left is the libraries' check in every `t run`, `t build` and `t test`, below. Related: the Q4
work (typed-only library bodies, 0.94.2) brought an empty `t check` from 285 ms down to 88 ms.

## A build's fixed cost (retrospective 25)

`t check` types the libraries' bodies only (Q4); `t run`, `t build` and `t test` check core,
alloc and std in full, borrow checking and proofs, every time. `t build --emit-c` of
`fn main() {}`, best of 5, against `t check` of it:

| `t` | check | build |
|---|---|---|
| 0.110.0 | 0.14 s | 0.70 s |
| 0.116.0 | 0.12 s | 0.91 s |
| 0.119.1 | 0.14 s | 1.05 s |
| 0.122.1 | 0.14 s | 1.06 s |
| 0.126.0 | 0.14 s | 1.10 s |
| 0.127.0 | 0.14 s | 0.50 s (at once, step 119) |

So a second of every run and test of every program goes to proving the same libraries again,
and it grows with them (floats and their math from 0.109.0, maps at 0.119.0). The libraries are
fixed per binary: a cache of their check (step 1 above) takes it away from all but the first
run, and nothing else needs to change; proving less of them where a build doesn't need it (a
debug build keeps every check, so what's proved of a library's body decides nothing there) would
be a trust change, as Q4's first plan was. t-fmt's own check, 6.4 s at 0.126.0, wanted its
bodies checked at once, which step 119 did.

## What's left: the libraries' bodies a program reaches

A program reaches a tenth of the libraries' functions: monomorphising t-fmt reaches about 140
of them, t-chess about 100, of about 1,080. `t check` already only types the rest (Q4), and
checks one in full when a const needs it (`Evaluated::Unchecked`, which today finishes them
all). Two ways to stop checking the rest in a build, each without proving less of what's run:

1. Check in full only what lowering reaches: mono asks for a library function's MIR, which is
   checked then, with what it reaches in turn. What's proved of a body is what it was, so a
   release build elides the same checks. Needs `finish_library_bodies` per function, and
   whatever it reads of the others' (effects inferred, measures, consts) checked before it.
2. Keep the libraries' check on disk, once per `t` binary: nothing else changes, but it's a
   format for all the checker keeps (about 130 fields), and a cache to keep right.

The first costs nothing per binary and is the same work Q4 began; the second would also take
`t check`'s 0.15 s down. Measure what each leaves first: what checking t-fmt's 140 takes, and
what reading the full check back would.
