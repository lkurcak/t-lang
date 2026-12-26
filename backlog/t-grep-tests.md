[← Backlog](../BACKLOG.md)

# What t-grep's tests miss

Found by the review of t-grep, 26 Dec 2026: t-grep was broken in 69 ways, each in a copy, and its
unit tests, its transcript (compiled) and `tests/terminal.py` were run on 0.152.0. They caught 21.
Of the other 48, seven change nothing that's printed (most of them speed alone), and six are on the
backlog already: a closed output ([t-grep holds a file's lines](t-grep-whole-file.md)) and a 0 byte
past the first piece ([its binary files](t-grep-binary.md)). The other 35 follow. The code is right
in each of them today.

## The walk (`walk.t`)

- **One `.gitignore` under another.** Three breaks pass: the shallowest deciding in place of the
  deepest, a deeper `!` ignored, and a directory's rules kept once the walk has left it. In
  `tests/tree`, no rule of `sub/.gitignore` goes against one above it, and nothing walked after `sub`
  is named as its rule says. This tree catches all three, where only `b/gen.txt`, `b/c/gen.txt`,
  `b/c/only.txt` and `b2/only.txt` are searched, as git says too:

  ```text
  .gitignore    gen.txt
  b/.gitignore  !gen.txt
                /only.txt
  files         gen.txt a/gen.txt b/gen.txt b/only.txt b/c/gen.txt b/c/only.txt
                b2/gen.txt b2/only.txt
  ```

- **What it skips or can't read.** Symbolic links followed and a FIFO opened (which hangs); and no
  word of a directory or a `.gitignore` it can't read, or of a name that isn't UTF-8. Only a path
  that isn't there is tested, and it's a root's.
- `tests/tree/` for `tests/tree`: its paths could have two `/`s.

## `.gitignore`s (`ignore.t`)

Lines that end in `\r\n`; a space at the end kept by a `\`; `]` just after `[!`; the last byte of a
range; a `\` in a class; and a class that matches a `/`.

[gitignore.py](t-grep-tests/gitignore.py) makes random trees with random `.gitignore`s, one often
against another above it, and compares the files tgrep searches with those `git ls-files -o
--exclude-standard` lists. Its 200 trees take 2.3 seconds, and catch the walk's first three breaks,
above. tgrep and git agree on 4,000. They differ only on what ripgrep doesn't read either,
`[[:alpha:]]` and `***/`, so the script makes neither. It could run in `tests/run.sh`, as its seed
is always the same.

## A file's search (`search.t`, `pool.t`, `main.t`)

- **A line longer than the buffer loses its start**: `make_room` without its `copy_from_slice`
  passes, as `tests/big/long.txt` is searched only for `needle`, at the line's end. `-c` of what the
  line starts with catches it.
- A last line of one byte with no `\n`, lost.
- `-w` trying again from a match's end, and not a byte after its start: `-w 'ab-ab|b-ab|ab'` finds
  a line of `xab-ab`.
- `-c` with `-l` printing both; with no path, no paths before the lines (the one run with no path
  is `-l`'s).
- `--color` with a pattern that can be empty, `x*|b`: the colors stop at the first empty match. Each
  empty match is colored too, `\x1b[1;31m\x1b[0m`, which nobody sees and ripgrep doesn't print.
- A write that fails (`> /dev/full`) with no message, and what's printed not flushed before an
  error's line.

## The command line (`args.t`)

- **No run has any of six long options**: `--ignore-case`, `--invert-match`, `--word-regexp`,
  `--count`, `--files-with-matches` and `--line-number`. Each passes as another one's.
- `--count=3` taken, `--threads` or `-j` with no value, a second `--` as the pattern, and `-` as one.

## Where they'd go

Most are a line or two in `main.run`, with a few files in `tests/tree`. What git can't hold (a FIFO,
a directory nobody may read) and `/dev/full` need a script like `tests/terminal.py`, which
the closed output needs too.
