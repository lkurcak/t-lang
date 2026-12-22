# C. The commands

Everything is the one command, `t`. With a program to try them on:

```rust,file=hello.t
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    for word in os.args.iter() {
        out.line(&f"Hello, {word}!")?;
    }
    Ok(())
}
```

## Running

`t hello.t` checks the program, compiles it, and runs it. What's after the file's name is
handed to the program, as its arguments:

```text
$ t hello.t T world
Hello, T!
Hello, world!
```

`t --interp hello.t` runs it in T's interpreter. That's slower, and wants no C compiler. It
also looks again, as it goes, at everything the checker proved and at what `unsafe` code
promised, so it's the one to reach for when a program does what the checker said it
couldn't. It can't follow a call into C.

```text
$ t --interp hello.t T
Hello, T!
```

A program that ran to its end has status 0, or what its `main` gave: an `ExitCode`, or 1 for
an `Err`. One that panicked has 101, after a `runtime error` that says where. One that `t`
refused never started, and `t` itself has status 1.

And one that couldn't write the last of its output as it ended has 1, whatever `main` gave.
On Linux, `/dev/full` is a file that's always full:

```text
$ t hello.t T > /dev/full; echo "status $?"
runtime error: cannot flush stdout: No space left on device (os error 28)
 --> hello.t:1:4
  |
1 | fn main(os: std::Os) -> Result<(), std::io::Error> {
  |    ^^^^
status 1
```

## Checking

`t check hello.t` checks and stops there. It prints nothing when there's nothing to say, and
what it warns of that's unused, a function that nothing calls, waits until there are no
errors. `--deny-warnings` makes a warning a failure.

It takes one file, or a directory, or nothing, which is the directory it's run in. Of a
directory it checks every program and library under it, and those are the files called
`main.t` and `lib.t`, and any that a `t.toml` names as programs: `programs = ["powers.t"]`. A
lone `powers.t` in a directory isn't one of them, and is checked by its name.

## Building

`t build hello.t` compiles to a program named like the file, and `-o` names it otherwise:

```text
$ t build hello.t
$ ./hello there
Hello, there!
$ t build --release -o hi hello.t
$ ./hi you
Hello, you!
```

A program built or run without `--release` checks again as it runs what the checker proved, an
index in range, say, in case the checker itself was wrong. `--release` leaves those checks
out. What wasn't proved, as arithmetic in a function that says `with panic`, is checked either
way.

The C compiler is the one `$CC` names, or else `clang`, or else `cc`.

## Testing

`t test hello.t` runs each function marked `#[test]`, each as a program of its own, and then
the program's transcript if it has one: the file named like it with `.run` for `.t`. In a
transcript, a line that starts with two spaces and a `$` is a run of the program, the indented
lines after it are what it should print, to its output and to where errors go alike, and a
last line like `[2]` is the status it should end with, if that isn't 0. A run starts in the
transcript's directory. [Chapter 5](05-life-on-a-torus.md#the-program) has one, and
[chapter 8](08-a-grep.md#tested-as-its-run) another.

- `t test hello.t blink` runs only the tests with `blink` in their names.
- `t test --bless hello.t` writes into the transcript what each run prints now.
- `t test`, with a directory or with nothing, tests every program and library under it, the
  same ones that `t check` finds there.

## Formatting

`t fmt hello.t` rewrites the file as T is usually laid out. `t fmt --check hello.t` changes
nothing, and prints what it would change. Every listing in this book is as `t fmt` leaves it.

## A program of several files

A program in a file called `main.t` can have modules in files beside it, `mod board;` for
`board.t` ([chapter 5](05-life-on-a-torus.md#a-board-first-try)), and a `t.toml` beside it
that says what other packages it uses ([chapter 10](10-under-the-floor.md#two-packages)):

```toml
libraries = ["alloc", "std"]
programs = ["sieve.t"]

[dependencies]
bytes = { path = "bytes" }
```

`libraries` is which of T's own it uses besides `core`: `alloc` for `List`, `String` and `Map`,
`std` for `main`'s `os`. `programs` names the programs in the directory that aren't called
`main.t`. A file with no `t.toml` beside it, or not named in one, is a program on its own,
with all of T's libraries.

A library starts in `lib.t`, and `t check` and `t test` take it as they take a program.

`t --help` has the rest: the language server for editors, `t lsp`, and building for a machine
with no operating system.
