# Step 132: transcripts

Code: `src/runs.rs` (`Transcript`, `Command`, `Ended::render`); in
`src/lib.rs`, `run_transcript`, `run_built`, `Fixture` and `Files`, and
what `test_files` and `test_native` do after the tests; `Sources::seen_from`
(`src/source.rs`); `--bless` in `src/main.rs`.

A test takes no `Os` (docs/31-tests.md), so what a program prints, given
what it reads, was a script's to test. Six of T's programs had one, each
its own: tcalc's, t-nonograms', t-chess', t-maze's and t-life's ran the
program, compared what it printed with a file, and rewrote the file with
`BLESS=1`; t-aoc26's read a table of arguments, input files and answers,
and its first day's `FRICTION.md` asked for `t test` to do it. Now a
program can say, beside itself, how it's run and what it prints:

```text
The example, both parts.

  $ aoc 1 < example.txt
  186276
  $ aoc 2 < example.txt
  193050

A part that isn't one.

  $ aoc 3 < example.txt
  error: expected at most one part argument, 1 or 2
  [1]
```

That's `main.run`, beside t-aoc26's first day's `main.t`, and `t test
main.t` runs its tests and then each run:

```text
test main.run:3: aoc 1 < example.txt ... ok
test main.run:5: aoc 2 < example.txt ... ok
test main.run:10: aoc 3 < example.txt ... ok

3 passed; 0 failed
```

## A transcript

A program's transcript is the file named as it is, with `.run` for `.t`,
in its directory: `main.run` for `main.t`, `part2.run` for `part2.t`. Its
lines are of three kinds:

- **A run**: two spaces, `$` and a space, then what it runs. The first
  word is the program's name, what it's started as, which
  `os.args.program()` gives. The others are its arguments. `<` and a file,
  as one word or two, is its input, from the transcript's directory; with
  none, the input has ended before it's read.
- **What it printed**: the lines after a run that start with two spaces,
  each without them. An empty line among them is an empty line printed,
  as an editor that takes the spaces off the end of a line leaves it.
- **Prose**: every other line. Nothing reads it.

Words are apart by spaces. A word can be quoted, in `'` or `"`, which keep
what's in them as it is, spaces too, and a word can be in parts, quoted
and not: `--name='a b'`. There's no shell: no variables, globs, pipes or
redirections but `<`. A `|`, `>`, `&` or `;` that isn't quoted is refused,
rather than passed to the program as an argument it wasn't meant to be.

What a run prints is what it writes, to its output and to where errors
go, in the order it wrote them, as a terminal shows it: an error `main`
gives back, `error: ...`, and a panic's message are in it. How it ended is
the last line, in brackets, if it didn't end as it should, with status 0
after a line break:

| ended | the last line |
| --- | --- |
| with status 1, or 101 for a panic | `[1]`, `[101]` |
| by a signal, as `unsafe` code that reads where nothing is may end one | `[signal 11]` |
| with no line break after what it printed last | `[no newline]` |
| both | `[1, no newline]` |
| as it should, its last line printed one of these | `[0]` |

The last row is what makes a transcript say one thing (lemma R1): a
program that prints `[1]` and ends with status 0 has `[1]` and `[0]`, and
one that prints nothing and ends with status 1 has `[1]` alone.

## How a run runs

As `t run` would run the program in its directory: compiled, the program
`t build` makes, which `t test` builds once for all the runs, started with
the run's arguments, as its name, with the file as its input, and with the
process's environment. `t test --interp` runs each in the interpreter, as
`t run --interp` would, with its streams in memory. A `--release` build
leaves out what the checker proved, as for the tests.

Its messages name the program's files from its directory, as `t run` would
there: `t test day-01/main.t`, from the repository's root, shows a panic in
`parts.t` as `parts.t:4:6`, not `day-01/parts.t:4:6`. So a transcript says
the same wherever `t test` is run from, and so does a file the program
reads, `held.txt`, which is the directory's.

```text
A panic, shown in the module's file from the program's directory.

  $ count panic
  runtime error: panicked: `unwrap` of `None`
   --> parts.t:4:6
    |
  4 |     *xs.as_slice().get(n).unwrap()
    |      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  [101]
```

The compiled program and the interpreter print the same, panics and
`main`'s errors too (docs/44-runs-and-holes.md), so one transcript is for
both: t-nonograms' script ran both, and compared each with one file.

A run's name is where it is and what it runs, `main.run:3: aoc 1 <
example.txt`, and `t test main.t aoc` runs the runs and tests whose names
have `aoc` in them.

## When it printed something else

The run fails, and `t test` shows the diff from the transcript to the
transcript as the run went, with its lines' numbers:

```text
test main.run:3: count lines < input.txt ... FAILED

--- main.run:3: count lines < input.txt
--- main.run
+++ main.run (as it ran)
@@ -1,7 +1,7 @@
 What `count` does with each first argument.
 
   $ count lines < input.txt
-  5
+  2
   $ count words <input.txt
   3
```

`t test --bless main.t` writes that into the transcript, for each run that
printed something else, and those don't fail: `git diff` then shows what
changed. Everything else is kept as it was: the prose, the runs, and what
the others printed. A run that can't be read, `$ count 'open`, or whose
input isn't there, fails, and `--bless` writes nothing for it. So a new
run is written as its command alone, and `--bless` fills in what it prints.

## Why it's sound

What `t test` says of a transcript is true of the program: a run passes
only if, run as `t run` would run it, the program prints what the
transcript says and ends as it says.

- **R1, a transcript says one thing.** No two ways a run can end, what it
  printed and its status, are written the same, but for the bytes of a
  line break, `\n` or `\r\n`, which are one, and bytes that aren't UTF-8,
  which are shown as `\u{FFFD}`. A line printed is written with two spaces
  before it, and nothing else is, but the last line, which says how the
  run ended. It's written exactly where the run didn't end as it should
  (the table above), and the last line printed would be read as one, so
  reading the lines back gives the run's end (`render_is_read_back` tries
  each case against each). Comparing the lines is comparing the ends.
- **R2, a run is `t run`.** Compiled, the program is the C `t build`
  writes, `cgen::emit` of the same lowered program with the same options,
  but for the names of files in messages, which `Sources::seen_from` gives
  from the program's directory; it's started as `t run` starts it, with
  the arguments and input in place of the terminal's. Interpreted, it's
  `interp::run_entry` of `main`, as `t run --interp`, with `Fixture` for
  its streams, which keeps what's written, to either, in order, as the
  terminal would show it; an error that stops the program is rendered as
  `t run` renders it.
- **R3, `--bless` writes what ran.** It replaces the lines of a run that
  printed something else with what it printed, and nothing else: by R1,
  the transcript it writes then says how each run ended, and `t test` of
  it passes, if the program does the same again.

What it doesn't promise is that a run does the same again. A program
that reads the time, or the entropy, or a variable of its environment,
prints what those are; and runs aren't tests, which share nothing: a run
that writes a file in its directory leaves it there for the next.

## Tests

`tests/runs/count` is a program and its transcript, which `tests/cli.rs`
runs compiled and interpreted, from the repository's root: a run reading
a file, one reading its input, one named, a panic in a module, an error
written where errors go and `main`'s, and a prompt with no line break.
Then a copy of it, with one run wrong and one new, fails, with the diff,
and `--bless` writes both, as the transcript would have them. Runs that
can't run fail, and aren't written. `tests/runs/library` has a
transcript, and no `main` to run.

The tests of `src/runs.rs` read transcripts, and their mistakes, and try
R1: each of sixteen ways to end, empty, `[1]` printed, no line break, a
signal, and so on, is written and read back, and written unlike each
other.

Each test fails without the part it's for: the paths from the program's
directory, for the interpreter and for the compiled program, the run's
directory, for each, and the program's name, for each.

## What it doesn't do

- **Nothing that changes from run to run.** t-life's `--bench` prints how
  long each generation took, which its script takes out with `sed`; and
  t-mnist's training, how long it trained. A transcript has no pattern
  for part of a line, as cram's `(re)`, so those stay a script's.
- **No shell.** No `VAR=value` before a run, no pipes, and no `2>&1`, as
  both streams are in what it printed already. A run that wants another
  environment is a script's.
- **No terminal.** A run's input is a file, or ended, and its output isn't
  a terminal: t-maze's, t-life's and t-nonograms' keys, which their
  `tests/terminal.py` plays on a terminal, stay a script's.
- **One transcript a program, found by its name.** Since step 133, `t
  test` of a directory tests every program under it, as t-aoc26's eleven
  days, each with its transcript, and `part1.t` and `part2.t` a `t.toml`
  lists share their modules (docs/133-several-programs.md).
- **No time limit**, as there's none for tests: a run that never ends
  keeps `t test` waiting.
- **Runs one after another**, as tests are, each compiled program started
  when the one before ended.
- **No run for one way alone.** A transcript is for the compiled program
  and the interpreter alike, and `t test --interp main.t main.run` runs
  all its runs, by their names: t-maze's agent learning for 1000 lessons,
  28 s compiled and minutes interpreted, stays its script's.
- **A compiled run's name on Windows** is where it was built: Windows
  starts a program as its path. But programs aren't compiled there yet
  (docs/44-runs-and-holes.md), and the interpreter's is the run's.

## Decisions

- **D1 (Claude's): a transcript beside the program, named as it is,**
  rather than runs listed in `t.toml` or in attributes of `main`: a run
  and what it printed are side by side, as a terminal shows them, and one
  file holds a program's. Two programs in a directory, `part1.t` and
  `part2.t`, have one each, and a program with no manifest, as t-aoc26's
  days, needs none.
- **D2 (Claude's): cram's shape,** which Mercurial's tests and dune's
  have used for years: two spaces before what's run and what it printed,
  prose between, and the status in brackets. Its `(no-eol)` is
  `[no newline]` here, a line of its own as the status is, and `[0]`
  makes it say one thing (R1), where cram's doesn't.
- **D3 (Claude's): no shell.** A transcript runs its program alone: a
  shell would be a second language in every test, which Windows hasn't,
  and the shell's quoting is more than a program's arguments need.
- **D4 (Claude's): what's written where errors go is in what it
  printed,** in order, as a terminal shows it, rather than apart or left
  out: t-life's and t-maze's scripts asked for it with `2>&1`, and an
  error's message is what a run that fails is for.
- **D5 (Claude's): in the program's directory, with its files named from
  there,** so a transcript says the same wherever `t test` is run, and a
  file a program reads is beside it, as it is when it's run there.
- **D6 (Claude's): `--bless`,** as rustc's tests', not `BLESS=1`: a flag
  of the one command that writes, and only where a run printed something
  else, so a transcript's prose and layout are the author's.
- **D7 (Claude's): compiled unless `--interp`,** as `t test`'s tests are,
  one transcript for both, as T's programs' scripts ran both against one
  file.

## Exercises

1. A program prints `[1]` and ends with status 0. Write its run's lines
   with and without the `[0]` rule, and find the run that would pass
   against the second wrongly.
2. Why does an empty line among what a run printed count as printed, but
   one after the last line that starts with two spaces not? What would go
   wrong the other way?
3. `t test` could run each run in a copy of the program's directory, so
   that runs share nothing. What would it cost t-mnist, and what would a
   run that wants to see another's file do instead?
4. Write a transcript for t-maze's game, whose script runs `maze 12 6 42`
   and six others with no input. Which of its script's checks can't it
   replace?

## Reading

- Brodie Rao, *Cram: functional tests for command line applications*
  (2010), and the tests of Mercurial (`tests/*.t`, run by
  `run-tests.py`), whose shape this is; dune's cram tests, which have it
  too.
- The Rust compiler's test suite, `compiletest`, whose `--bless` writes
  what a test printed; and `trycmd`, which runs a Rust program as a
  Markdown file of its commands and output says.
- Jane Street, *Testing with expectations* (2015), on tests whose
  expected output the tool writes, and a person reads.
