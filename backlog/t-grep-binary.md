[← Backlog](../BACKLOG.md)

# t-grep's binary files, beside ripgrep's

Found by the review of t-grep, 21 Dec 2026.

The README says "A file with a 0 byte in it is binary, and skipped: nothing of it is printed."
`Searcher::file` (`search.t`) looks for a 0 byte in each piece it reads (64 KiB at first). Where
it finds one, it clears what it printed and gives `Outcome::Binary`, which `pool.t` counts as no
line. Compared with ripgrep 14.1.0 and GNU grep 3.11, with tgrep built by t 0.145.0, there are
three differences:

- **A binary file named on the command line.** In `tests/tree`, `tgrep apple bin.dat` prints
  nothing and ends with 1. ripgrep prints `binary file matches (found "\0" byte around offset
  5)`, GNU grep prints `grep: bin.dat: binary file matches`, and both end with 0. In a walk, all
  three skip the file (tgrep's `-c pie tests/tree` matches ripgrep's). A script that asks whether
  a file it names has a line gets a different answer from tgrep.
- **A 0 byte past the first piece.** Take a file whose first line has `apple` and whose 0 byte is
  at byte 120,017, in a directory that's searched. ripgrep prints the first line, then
  `./late0.txt: WARNING: stopped searching binary file after match (found "\0" byte around
  offset 120017)`. tgrep prints nothing of the file. With `-c`, both print nothing for it, as
  ripgrep counts no lines in a binary file.
- **`-l` lists that file**, as ripgrep does, because it stops at the first line, before it reads
  the 0 byte. So the README's "nothing of it is printed" isn't true.

The README's "Where it isn't ripgrep" names none of these. No test has a 0 byte past the first
piece: `bin.dat`'s is at byte 5. The file, for a test:

```python
open("late0.txt", "wb").write(b"apple first\n" + b"filler line\n" * 10000 + b"apple\x00late\n")
```

## What to do

Handle the first as GNU grep and ripgrep do, since that's what a script expects: when a file named
on the command line has a line, tgrep says it matches, and the status counts it. The second
follows from [t-grep holds a file's lines](t-grep-whole-file.md): once lines before the 0 byte
may have been written, tgrep stops there and says so, as ripgrep does. Then the README says
whatever difference is left, and `main.run` has both cases.
