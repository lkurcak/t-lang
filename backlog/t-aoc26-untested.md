[← Backlog](../BACKLOG.md)

# What t-aoc26's examples never reach

Found by the review of t-aoc26, 18 Dec 2026, with t 0.143.0. Each of these is right today, and no
case would tell if it broke. A transcript takes each, as a case of the day's `main.run` and an
example beside it, blessed with `t test --bless day-NN/main.t`.

## Day 9's second try at an edge

Part 2's `Circuit::finish` sets an undecided edge, and if that fails, solves again without it (the
README's "it tries both settings for an undecided edge"). No example reaches it: in a copy, with a
`panic` in its place, the three Part 2 cases pass.

Against a brute-force search of every loop, on random boards of up to 6 by 6 tiles: of 200 with one
loop, all agreed and none reached the branch, as propagation decides them; of 200 with several
loops, each reached it and gave one of theirs; of 200 with none, each said "traces cannot form a
single closed loop", 18 after reaching it. The smallest that reaches it is 3 by 5 `.`s, 15 tiles,
which no loop through all can cover, as a loop on a grid has an even length:

```
...
...
...
...
...
```

`aoc 2` of it says "error: traces cannot form a single closed loop" and ends `[1]`.

## Day 11's count past 10^19

`count_locations` gives the count as two base-10^19 limbs, and `main` prints a high one as
`f"{high}{low:019}"`. Every example's count is below 41. Read from the last line up, these 128
lines take 2026 to -1 (`acc + 2027`), double `[-2^k, -1]` to `[-2^(k+1), -1]` 63 times (a
reflection about -1/2 of what's at least 0, then `acc + 2^k`, for k from 0 to 62), and reflect
`[-2^63, -1]` once more, so 2^64 locations end at 2026:

```python
lines = ["acc = -1 - acc if acc > -1"]
for k in range(62, -1, -1):
    lines += [f"acc = acc + {2**k}", "acc = -1 - acc if acc > -1"]
lines.append("acc = acc + 2027")
```

`aoc 2` of it prints 18446744073709551616. Its low limb has no leading zero: with the first line
`acc = -8446744073709551612 - acc if acc > -1`, the last reflection adds 10^19 + 5 - 2^63, and it
prints 10000000000000000005, compiled and interpreted.

## Each day's errors

No case runs a day with no part, which the README says runs Part 1, or with a part it hasn't, or
on input it refuses, though a transcript holds what goes to stderr and the status. Tried on day 9:

```
  $ aoc < example.txt
  290521
  $ aoc 3 < example.txt
  error: expected at most one part argument, 1 or 2
  [1]
```

One of each in every day's transcript, and one input each day refuses, with what its `Display`
says.
