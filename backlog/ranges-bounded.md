[← Backlog](../BACKLOG.md)

# Ranges as bounded iterators (step 124): what's left

On branch `step-124` (WIP commits): `Range<usize>` is bounded and exact, laws at one type of a
generic impl are proved from the method's contract (L7), a measure's `if` is one variable
(`Walk::choose`), and docs/124, CHANGELOG, README, Cargo 0.132.0 and BACKLOG's Done line are
written. The last full run had four failures:

1. **Speed (must fix before merging).** `proof_work`'s `an_enum_of_refined_pairs`: 9,132
   refutations, where the limit is 4,200. Two nested `for`s over ranges check in 539 ms; 0.131.0
   takes 312. Without either impl it's 234, and without `ExactSizeIterator` alone 477. So being
   bounded costs about 240 ms. Find out whether that's the laws each `next` learns
   (`Walk::with_laws`) or the item invariants of a `for` over a bounded iterator
   (`mir.rs:776`), then make it cheaper. Raise the test's limit only with a comment saying why.
2. `docs/124-ranges-bounded.md`'s examples at lines 17 and 121: line up the `// expect:` comments
   as `t fmt` does (the docs test prints the diff).
3. `tests/t/const_table_read_in_place.mono`: `t mono`'s output changed with core's ranges. Read
   the diff, then `BLESS=1` if it's only the new impls.
4. `tests/t/items_map.t`'s `main` can't panic now: done (`with alloc`). Rerun to confirm.

Then: clippy on stable and `cargo fmt --all --check`; timing per `CLAUDE.md` ("Speed"), with
`scratchpad timing.py` redone; every downstream program's `tests/run.sh`; the PR (drafted:
title `feat: ranges as bounded iterators (step 124)`); merge, then bump the pins.
