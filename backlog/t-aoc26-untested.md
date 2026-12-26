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

## Since: solvers that are wrong, and pass

Found by the review of 26 Dec 2026, with t 0.152.0. 367 copies of the solvers, each with one
operator changed: 59 didn't check, the examples caught 228, and 80 passed. Read one by one, most of
the 80 do what the original does, differ only in what they refuse, or are day 9's and day 11's,
above. The 13 that looked wrong were run against brute force, which the solvers as they are always
matched, and seven gave wrong answers:

| Where | Changed | Caught by |
| --- | --- | --- |
| `day-10/flow.t:70` | a tile whose cost falls again isn't looked at again | reroute |
| `day-10/flow.t:71` | the search stops at the first way to a shelter | reroute |
| `day-10/main.t:92` | no way between the first two rows' first tiles | reroute |
| `day-10/broadcast.t:23` | a robot leaves a row's right end for the next row | edges |
| `day-10/broadcast.t:25` | a robot leaves a row's left end for the row before | edges |
| `day-07/main.t:352` | an instruction that adds nothing is a contradiction | redundant |
| `day-12/paths.t:143` | the search ends at the first outdated entry of its heap | the test |

Three examples and a test catch them all. Each was tried: it passes on the solver as it is and fails
on each it's to catch.

- `day-10/example-reroute.txt`, `aoc 1` gives 3:

  ```
  @S@S
  SS.@
  ```

- `day-10/example-edges.txt`, `aoc 2` gives 2:

  ```
  S.@
  S@S
  ```

- `day-07/example-redundant.txt`, `aoc 2` gives 3,4:

  ```
  X is at 3,4
  A is +1,0 from X
  A is at 4,4
  ```

- Day 12's needs one expansion, not the puzzle's eight, so it's a `#[test]` in its `main.t`, as
  day 6's is:

  ```rust
  #[test]
  fn a_shorter_way_found_later() {
      let Ok(rooms) = parse("Room \"T\":\n\nTTT\nTTT\nTTT\n\n..\n#.\n") else { panic("rooms") };
      let Ok(steps) = paths::shortest_crossing(&rooms, 1) else { panic("no way") };
      assert_eq(&steps, &17);
  }
  ```
