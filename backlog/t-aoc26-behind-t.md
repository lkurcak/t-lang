[← Backlog](../BACKLOG.md)

# t-aoc26 behind T

Found by the review of t-aoc26, 18 Dec 2026, with t 0.143.0.

## FRICTION.md

- Day 11's "Holding interval endpoints and counts beyond 64 bits" ends "On t-lang's backlog (Now,
  the owner's to decide)". The owner decided on 12 Dec: no `i128` or `u128` (#232, and "Design
  decisions worth noticing" in `docs/11-integers.md`), and numbers past 64 bits are a library's,
  if one is built (Later). So `reverse.t`'s two limbs stay, and the entry can say so, as day 8's
  says "By design".
- Day 1's "Running the whole project with one `t test` command" links
  `[Checked-in cases](tests/examples.tsv)`, which went with t 0.142.0 (t-aoc26#38).
- "Verification · t 0.119.0" says `mod helper;` from a `part2.t` still fails, and that the notes
  on CI's install and on CLI fixtures are unsettled. Day 1's entries have since said the first was
  fixed in 0.141.0 and the fixtures in 0.140.0. CI's install ("Installing a pinned T compiler in
  CI", which says no more) is settled once [t-aoc26 calls forge's `t-ci.yml`](t-aoc26-ci.md). The
  section can go, or say where each went.

## Workarounds T has covered

AGENTS.md has the project record what it can remove once T covers a gap. Two are recorded and
still in the code, and a third isn't recorded. Each was tried in a copy: it checks with
`--deny-warnings`, and the day's cases pass, compiled and interpreted.

- Day 7's `normalize` builds a second map to divide each coefficient ("Updating every value in a
  map"). With `mut self`, `self.terms.values_mut()` (0.143.0) divides them in place, and
  `normalize` no longer allocates: its `with alloc` warns, and goes.
- Day 12's `min(best.unwrap_or(*distance), *distance)` compares the first distance with itself
  ("Mapping an optional distance with a fallback"). `best.map_or(*distance, |previous|
  min(previous, *distance))` (0.142.0) says both cases.
- Days 5 and 6 keep sets as `Map<u64, ()>`: day 5's `seen`, and day 6's `Graph`, a
  `Map<u64, Map<u64, ()>>`. `alloc::set::Set` has been there since 0.119.0, as day 1's "Counting
  by key" says: `seen.insert(reached)` gives whether it's new, and `for neighbor in neighbors`
  takes a `&Set`.

The two entries then say they were removed, and with which `t`, as day 1's "Removed with t
0.142.0" does for `tests/examples.tsv`.

## The README

Its "Tests" section sits between days 5 and 6: it was written with day 1, days 2 to 5 went above
it and 6 to 12 below. After the days, or before them, it would read as the project's, not a day's.

## Since: found by the review of 26 Dec 2026

The findings above still hold on 0.152.0. These are new, each tried in a copy: it checks with
`--deny-warnings`, and the day's cases pass, compiled and interpreted.

- Day 1 ranks its IDs by hand: a `Frequency`, `Ranking::prefers`, and a loop that moves each ID
  down three slots. T sorts since 0.148.0 and matches slices since 0.151.0. The map gives the IDs
  in order and `sort_by` keeps ties so, the smaller first, which is the puzzle's rule:

  ```rust
  let mut ranked: List<(u64, usize)> = counts.iter().map(|(id, count)| (*id, *count)).collect();
  ranked.sort_by(|a, b| match ranking {
      Ranking::MostCommon => b.1.cmp(&a.1),
      Ranking::LeastCommon => a.1.cmp(&b.1),
  });
  let [(first, _), (second, _), (third, _), ..] = ranked.as_slice() else {
      return Err(SolveError::TooFewIds);
  };
  ```

  `inventory.t` goes from 93 lines to 73, and gives what it gave on 300 random lists, each part.
  FRICTION.md's "What worked" describes the three slots.
- Loops that `collect` (step 127) and `all` replace: day 8's seed letters, day 12's rows and
  day 6's `corners`, twice, by `filter` and `map`; day 3's check of a row's bytes, and day 5's
  `is_decimal`.
- Day 3 spells out the lesser of two numbers twice, `if across < down { across } else { down }`, as
  the checker learns no bound from `core::cmp::min`. FRICTION.md, which is to have every workaround,
  doesn't say so. The backlog's item on `min` would take it out.

## Since: found by the review of 27 Dec 2026

With 0.152.4, tried the same way:

- Two loop invariants say what the checker now finds for itself: day 12's `invariant width > 0`, and
  day 8's `above <= STEP_LIMIT`. Day 8's other two are still needed.
