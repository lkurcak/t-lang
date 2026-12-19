[← Backlog](../BACKLOG.md)

# A grep of T's

The owner's idea, 17 Dec: some of Linux's coreutils, or something like ripgrep, as a test of
whether T is ready for real programs. A grep first, as it goes where no program of T's has:

- Most of coreutils call one system call each (`mkdir`, `chmod`, `ln`, `touch`, `stat`), so
  they would test how much of the system std reaches, one intrinsic at a time, and the checker
  hardly at all. Its text tools (`wc`, `sort`, `uniq`, `cut`, `tr`) are what t-aoc26 does every
  day. Some need what's out of scope: `env`, `xargs` and `timeout` start processes.
- A grep needs a regex engine, the biggest library of T's yet whose every index is proved:
  states and transitions are indices into lists, a DFA's table `table[state * 256 + byte]`,
  the shape the checker doesn't prove in nested loops (Later, "An index into a slice in three
  nested `for` loops").
- It reads bytes, not strings: a file's lines needn't be UTF-8, so it matches on `&[u8]`, with
  `.` and classes taking UTF-8 sequences. Big files a buffer at a time, with a line across two
  buffers; a file with a NUL is binary, and skipped.
- It walks directories, which std can't: `std::fs` has no `read_dir` and no metadata
  ("directories, metadata, seeking: not needed yet" in `docs/48-files.md`). And it skips what
  `.gitignore` says, so it matches globs.
- It searches files on several threads, from a queue of paths: `Threads::spawn`, `Atomic` and
  `Mutex` are there, and no program has used them on a shared queue.
- It exits 0 when something matched, 1 when nothing did and 2 on an error: `main` can give only
  0, 1 and 101 today (`ExitCode` in `docs/47-io.md`).
- It can be timed beside ripgrep and GNU grep on the same tree, the first time T's compiled
  code races a program people use for its speed (the math functions race glibc). A literal is
  found by skipping to its rarest byte, as `memchr` does, which T's C has to make fast.

## Order

1. Done, step 136 (0.144.0, `docs/136-directories.md`). A step of std's: directories
   (`Fs::read_dir`, each entry's name and kind), metadata (kind, length, whether it's a
   symlink) and an exit status from `main`. A name that isn't UTF-8,
   which Linux allows and Windows' unpaired UTF-16 halves are too, is an error in its place
   among the entries, `InvalidData` with the directory's path: the program says so and goes
   on, and a grep exits 2, as for a file it can't read. Never a name with `U+FFFD` in it,
   which opens nothing, and never skipped without a word. It's the rule D4 of the Os design
   gave arguments, checked where they're read. A path of bytes, beside `&str`, once a program
   needs to open such a file (the owner left it to Claude, 17 Dec).
2. `regex` in t-libs, on bytes: literals, classes, `.`, `^` and `$`, `*`, `+`, `?`, `{m,n}`,
   alternation and groups, compiled to an NFA and run as a Pike VM, linear in the input. A lazy
   DFA once the program is timed and it's what's slow. Each finding goes in t-libs'
   `FRICTION.md`.
3. The program, `lkurcak/t-grep`, public as the others are (the owner agreed, 17 Dec), under
   forge, in almanac's T project and the list of T's repos in `CLAUDE.md`, with its `FRICTION.md`:
   `PATTERN [PATH...]`, the directory it's in by default, recursive, `.gitignore` read; `-i`,
   `-v`, `-w`, `-c`, `-l`, line numbers and colors on a terminal. Its runs a `main.run`.
4. Timed beside ripgrep and GNU grep on t-lang's tree and a bigger one, on one thread and all.
   What it finds is triaged into steps, as every program's was.
