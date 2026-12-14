# Step 133: several programs

Code: in `src/load.rs`, `listed_programs`, what `Loader::program` and
`files` do with a file a `t.toml` lists, `programs` in `Loader::manifest`,
and `programs_under`, the walk; `check_all`, `test_all` and `test` in
`src/main.rs`; the roots `Docs::analyse` tries in `src/lsp.rs`; and
`Manifest::shared`, which `Checker::unused_dependencies` reads.

A program with modules in files of their own started in `main.t`, so two
programs couldn't share one: t-aoc26's first day wanted `part1.t` and
`part2.t` beside its `inventory.t`, and `t check part2.t` said that only a
program that starts in `main.t` has modules in files. It became one
`main.t` that takes the part as an argument. And `t test` took one file:
at the root of t-aoc26, with a program a day, it printed its usage, so
the repository kept a script that ran each day's cases, and its CI ran the
script (its `FRICTION.md`, "Sharing a module across puzzle parts" and
"Running the whole project with one `t test` command"). Now a `t.toml`
can list the files programs start in beside `main.t`:

```text
day-01/
  t.toml          programs = ["part1.t", "part2.t"]
                  libraries = ["alloc", "std"]
  inventory.t     (module `inventory` of both)
  part1.t         mod inventory;  fn main(os: std::Os) ..
  part1.run       (its transcript, docs/132-transcripts.md)
  part2.t         mod inventory;  fn main(os: std::Os) ..
  part2.run
```

and `t test` of a directory, or with none of `.`, tests every program and
library under it:

```text
$ t test
day-01/part1.t
test inventory::reads_each_line ... ok
test day-01/part1.run:3: part1 < example.txt ... ok

2 passed; 0 failed

day-01/part2.t
test inventory::reads_each_line ... ok
test day-01/part2.run:3: part2 < example.txt ... ok

2 passed; 0 failed

day-02/main.t
test day-02/main.run:3: aoc 1 < example.txt ... ok

1 passed; 0 failed

all 3 programs: 5 passed; 0 failed
```

## Programs a `t.toml` lists

`programs` in a `t.toml` is a list of files beside it, each where a
program of its package starts, as `main.t` is, which needn't be listed:

- Its modules' files are from its directory: `mod inventory;` in
  `part2.t` is `inventory.t`, as it is in `part1.t` and would be in
  `main.t`. Each program reads it as its own module, so each has its own
  copy, checked with it.
- It has the package's dependencies and libraries, which the `t.toml` lists
  for all its programs together. So a dependency only one of them names
  isn't unused in the other: the warning `unused_dependencies` isn't given
  for a package of several programs.
- It's named for its file: `t build part2.t` makes `part2`, its transcript
  is `part2.run`, and `t part2.t` runs it.

A name in `programs` is a file of T beside the `t.toml`, `part2.t`; not
`main.t`, which is a program anyway, nor `lib.t`, nor a file in another
directory, whose modules would be read from there, and which its own
`t.toml` lists. Each is listed once. A library's directory lists none: a
program there would read the library's modules as its own, a second copy
of each of its types, so a program that uses a library depends on it from
a directory of its own (docs/26-packages.md).

A file a `t.toml` lists is no module's, as `main.t` isn't:

```text
error: a module in a file of its own can't be called `part2`: its file,
       `part2.t`, is where a program starts, as the `t.toml` beside it
       lists it in `programs`
 --> main.t:1:5
  |
1 | mod part2;
  |     ^^^^^
```

and the message for a file that isn't where a program starts, and has a
`mod m;`, says how to make it one:

```text
error: `mod inventory;` is a module in a file of its own, which only a
       program that starts in `main.t`, or in a file the `t.toml` beside it
       lists in `programs`, or a library in `lib.t`, can have, and this one
       starts in `part2.t`; write its items here, in `mod inventory { .. }`,
       or list it in `programs` in a `t.toml` beside it, as in `programs =
       ["part2.t"]`
```

## Every program under a directory

`t test <dir>` and `t check <dir>`, and `t test` and `t check` with no
path, which are of `.`, walk the directory and do for each program and
library they find what they'd do for its file. They find, in each
directory, its `main.t`, its `lib.t`, and the files its `t.toml` lists, in
that order, then what's in each directory in it, by name. A directory
whose name starts with `.`, as `.git`, is passed over, and a link to a
directory isn't followed, so the walk ends. Paths are shown from the
directory, `day-01/part1.t` from `.`.

`t test` prints each one's path, then what `t test` of it prints, and at
the end how many tests and runs of all of them passed and failed, and which
of them failed, as a test or a run did, or as it didn't check:

```text
all 12 programs and 1 library: 48 passed; 1 failed
failed: day-07/main.t
```

`t check` says what `t check` of each says, and nothing if all check. A
`t.toml` that can't be read for its programs, or that lists a file that
isn't there, is said and fails, as a program that doesn't check does; a
directory with none at all is an error. A filter, `t test . part2`, and
`--bless`, `--interp`, `--release` and `--deny-warnings`, are for each.

## Why it's sound

- **S1, a file is one thing.** No file is read as both where a program
  starts and a module's: a module's file is never `main.t` or `lib.t`
  (docs/06d.1-files.md, docs/26-packages.md), and never a file the `t.toml`
  beside it lists, whether that's its own package's `t.toml` or one in a
  directory of its modules (`files`). So a file's program is still told
  from where it is, as an editor needs: the nearest `main.t`, `lib.t` or
  file listed above it that has it as a module's, or else it alone.
- **S2, a program listed is a program.** It's read as `main.t` is, by the
  same `Loader::program`, with the package's `t.toml` and dependencies; the
  one thing that changes is that its modules' files are read. Lemma F1 of
  docs/06d.1-files.md, that a file means what braces would, holds as it
  did, and nothing after reading knows where a program started. A program
  a `t.toml` lists checks and runs as it would written as `main.t` in a
  directory of its own, with its modules copied there.
- **S3, a directory passes only if each passed.** `t test` of a directory
  is `t test` of each file found, and it fails if any failed, if any
  didn't check, or if any place couldn't be read for its programs, so
  nothing it found and couldn't tell about is left out quietly.

What S3 doesn't say is that every program in the directory was tested:
only those the walk finds, which starts in a `main.t`, a `lib.t` or a file
listed. A program of one file, `scratch.t`, isn't found unless it's
listed.

## Tests

`tests/several` is a directory of two programs its `parts/t.toml` lists,
sharing a module, each with a transcript, a library in a directory of its
own, and a program under `.skipped` that doesn't check. `tests/cli.rs`
tests it, compiled and interpreted, from inside it with no path, and checks
it every way; then a directory of a program whose test fails, a `t.toml`
listing a file that isn't there, and a library's directory listing a
program, each said and failing. `tests/lsp.rs` opens a module's file of a
listed program, which alone would have no `main`. The golden tests
`pkg_programs` and `err_pkg_programs_*` try what a `t.toml` can list and a
module can be called. Each fails without the part it's for: the walk
passing over hidden directories, the listed file read as a program's
start, a place it couldn't tell about failing, the editor's roots, the
lint, and both cases of S1.

## What it doesn't do

- **A program of one file isn't found** unless a `t.toml` lists it: a
  `.t` file beside a `main.t` may be a module's, and only reading the
  programs would say which.
- **One after another.** Each program is checked, built and tested in
  turn, as each test of a program is: t-aoc26's twelve days, 48 runs and
  a test, take 14 seconds. The checks could run side by side.
- **A shared module is checked with each program**, and its tests run with
  each: `inventory::reads_each_line` twice above. An editor checks it as a
  module of the first program it finds that has it, `main.t`'s, then each
  listed in turn, so what only the other's use of it shows waits until
  that one is open.
- **No `t build`, `t run` or `t fmt` of a directory.** `t fmt` formats the
  files it's given, and a directory's could be every `.t` in it.
- **No root for a repository.** Each directory's `t.toml` is its own: a
  dependency of every day is listed in each, as a workspace's
  `[dependencies]` would say once.
- **Inputs that aren't in the repository.** t-aoc26 keeps its personal
  inputs out of it, and checked them with a second table of cases, run
  where they are. A transcript's run whose input isn't there fails, so
  runs of those stay a script's, or a transcript of their own kept out of
  the repository too.

## Decisions

- **D1 (Claude's): `programs`, a list of file names,** rather than
  Cargo's `[[bin]]` tables, each with a `name` and a `path`: a program is
  named for its file already (`t build`, transcripts), and its modules are
  beside it, so a table would say the same thing twice.
- **D2 (Claude's): beside the `t.toml` only.** A program's modules are
  read from its directory, so one in another directory has other modules,
  which makes it a package of its own, with its own `t.toml`.
- **D3 (Claude's): `main.t` isn't listed.** It's a program anyway, and a
  second way to say so would be one to keep the same.
- **D4 (Claude's): found by walking, not listed in a manifest of the
  repository,** as a workspace's `members` are: a fresh checkout tests
  with `t test`, and a new directory, t-aoc26's each day, is found with no
  list to keep. Directories starting with `.` are passed over; links
  aren't followed.
- **D5 (Claude's): `t test` and `t check` with no path are of `.`,** as
  `cargo test` is of its package; `t run`, `t build` and `t mono` still
  take one program.
- **D6 (Claude's): a library's directory lists no programs.** Cargo lets
  a package have a library and programs that use it; here a program
  beside a library would read the library's modules as its own, so its
  types would be other types than the library's to a third package.
- **D7 (Claude's): no `unused_dependencies` for a package of several
  programs,** rather than checking every program to see if any names it:
  each program is checked alone.

## Exercises

1. A file `a/x.t` is a module's file of `main.t` beside `a/`, and `a/t.toml`
   lists `x.t`. Which error does `t check main.t` give, and why must it,
   for the editor's sake?
2. Why can't `programs` list `days/part2.t`? Write the program it would
   be, and say which of its modules' files would be read.
3. `t test` of a directory runs a module's tests once for each program
   that has it. What would it take to run them once, and when would that
   be wrong?
4. Make the walk follow links to directories. What must it then keep, so
   that a link to `..` doesn't make it go on forever?

## Reading

- The Cargo Book, *Cargo Targets*: `[[bin]]`, and the programs found in
  `src/bin/` without being listed; and *Workspaces*, whose `members` list
  the packages a `cargo test` at the root tests.
- The `go` command's package patterns: `go test ./...` tests every package
  under a directory, passing over those whose names start with `.` or `_`.
- dune's documentation, *Overview* of `dune build @runtest`, which runs the
  tests of every directory of a project, found by its `dune` files.
