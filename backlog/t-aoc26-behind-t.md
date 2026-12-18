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
  CI", which says no more) is settled once forge manages t-aoc26 (forge-config's Later) and
  `forge bump` moves its pin. The section can go, or say where each went.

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
