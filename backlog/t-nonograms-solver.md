[← Backlog](../BACKLOG.md)

# t-nonograms' solver, which can freeze the game

Found by the review of t-nonograms, 18 Dec 2026.

The README says "A budget of guesses keeps a bad puzzle from hanging the game". It keeps it from
hanging forever, not for a minute and a half. `start` solves a puzzle before it shows it, to know
whether it has one solution, so the game says nothing while it waits.

Sixty 30x30 puzzles, each the clues of a picture whose cells were filled at even odds, each run
as `nonograms load pN.txt` built by t 0.143.0:

- 41 take under a second, and 13 from 1 to 6.3 s;
- three take 15, 34 and 36 s to say "more than one solution";
- three (seeds 27, 41 and 48) say "The solver gave up on this puzzle" after 91 to 94 s.

Seed 17 takes between 50,000 and 100,000 of the 200,000 guesses `BUDGET` allows: with 50,000 it
gives up, with 100,000 it decides.

A guess costs so much because `explore` starts each one with `by_lines`, which marks every row
and column to be solved again (`all(p.height)`, `all(p.width)`), where only the guessed cell's
row and column changed. Tried in a copy, `explore` given the marks, and each guess marking only
its own row and column: 36 s to 9.8, 15 to 4.7, 1.6 to 0.5, and the three that give up 22 to
25 s, each with the same answer, and the tests pass.

That's still too long to wait at a prompt. What else could bound it, for whoever takes this to
choose:

- A budget of work, not guesses (line solves, or cells the line solver reads), so a give-up
  comes in about a second whatever the size.
- Fewer guesses: the cell guessed in the line with the fewest unknowns, or probing (each unknown
  cell tried both ways by lines alone, keeping what both agree on) before guessing.
- The puzzle shown before it's solved, so the player isn't left at a silent prompt.

Then the README's sentence says what holds.

No test notices `BUDGET` made 20 (the review of the tests, 26 Dec 2026).

The puzzles, `python3 gen.py DIR 60 30 0.5`, written as `tests/corner.txt` is:

```python
import random, sys

def clue(line):
    out, run = [], 0
    for c in line + [False]:
        if c:
            run += 1
        elif run:
            out.append(run)
            run = 0
    return " ".join(map(str, out)) or "0"

d, n, size, p = sys.argv[1], int(sys.argv[2]), int(sys.argv[3]), float(sys.argv[4])
for seed in range(n):
    r = random.Random(seed)
    g = [[r.random() < p for _ in range(size)] for _ in range(size)]
    rows = ", ".join(clue(row) for row in g)
    cols = ", ".join(clue([row[x] for row in g]) for x in range(size))
    open(f"{d}/p{seed}.txt", "w").write(rows + "\n" + cols + "\n")
```
