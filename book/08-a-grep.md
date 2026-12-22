# 8. A grep

`grep` prints the lines of files that have a pattern in them. It's forty years older than T and
on every machine, and this chapter writes a small one. Two files to try it on, `wood.txt` and
`shells.txt`:

```text,file=wood.txt
How much wood would a woodchuck chuck
if a woodchuck could chuck wood?
As much wood as a woodchuck would chuck
if a woodchuck could chuck wood.
```

```text,file=shells.txt
She sells sea shells
by the sea shore.
```

```text,finished
$ t grep.t could wood.txt shells.txt
wood.txt:if a woodchuck could chuck wood?
wood.txt:if a woodchuck could chuck wood.
$ t grep.t -v wood < shells.txt
She sells sea shells
by the sea shore.
$ t grep.t sea shells.txt nothere.txt; echo "status $?"
shells.txt:She sells sea shells
shells.txt:by the sea shore.
grep: nothere.txt: not found (os error 2)
status 2
```

What comes after the program's file on the command line are its *arguments*: a pattern, then
the files to look in. With no file it reads its input, and `-v` turns it round, to the lines
without the pattern. Like every grep it ends with a *status* that a script can test: 0 if it
printed a line, 1 if it didn't, 2 if something went wrong.

It's the first program here that reaches for the world outside it: arguments, files, two
outputs, a status. In T all of that comes from one place, the `os` that `main` is handed, and
a function can touch only the part of it that it's handed in turn. So a function's signature
says what it can do to the world. That's what this program is for.

## Files, and how it ended

The first version is `grep PATTERN FILE...`, in three functions.

```rust,file=grep.t,part=use
//! grep: prints the lines of files that have a pattern in them.

use alloc::string::String;
use std::ExitCode;
use std::fs::{Fs, ReadFile};
use std::io::{Error, Stdout};
```

```rust,file=grep.t,part=search
/// Prints the lines of `input` that have `pattern` in them, each after
/// `name`, and says if there were any.
fn search(
    input: &mut ReadFile,
    name: &str,
    pattern: &str,
    out: &mut Stdout,
) -> Result<bool, Error> {
    let mut found = false;
    let mut line = String::new();
    while input.read_line(&mut line)? {
        if line.as_str().contains(pattern) {
            out.line(&f"{name}:{line}")?;
            found = true;
        }
    }
    Ok(found)
}

/// Searches the file at `path`.
fn search_file(fs: &Fs, path: &str, pattern: &str, out: &mut Stdout) -> Result<bool, Error> {
    let mut file = fs.open(path)?;
    search(&mut file, path, pattern, out)
}
```

A `ReadFile` is a file that's open for reading, and `read_line` reads it as `stdin`'s did in
chapter 4. `fs.open(path)` opens the file of that name, or says why it couldn't. The file is
closed again where `file` goes out of scope, at the end of `search_file`; nobody has to
remember to. (A file needn't be read by lines, or be text at all:
[appendix D](d-the-library.md#reading-and-writing) has the other ways.)

Both functions give back a `Result<bool, Error>`: whether any line was printed, or what went
wrong, which is whatever reading or writing gave. Each `?` passes it up.

```rust,file=grep.t,part=main
fn main(os: std::Os) -> ExitCode {
    let mut out = os.stdout;
    let mut err = os.stderr;
    let mut words = os.args.iter();
    let Some(pattern) = words.next() else {
        let _ = err.line("usage: grep PATTERN FILE...");
        return ExitCode::new(2);
    };
    let mut found = false;
    let mut failed = false;
    for path in words {
        match search_file(&os.fs, path, pattern, &mut out) {
            Ok(any) => found = found || any,
            Err(e) => {
                let _ = err.line(&f"grep: {path}: {e}");
                failed = true;
            },
        }
    }
    if failed {
        ExitCode::new(2)
    } else if found {
        ExitCode::success()
    } else {
        ExitCode::failure()
    }
}
```

```text
$ t grep.t could wood.txt shells.txt
wood.txt:if a woodchuck could chuck wood?
wood.txt:if a woodchuck could chuck wood.
$ t grep.t sea shells.txt nothere.txt; echo "status $?"
shells.txt:She sells sea shells
shells.txt:by the sea shore.
grep: nothere.txt: not found (os error 2)
status 2
$ t grep.t zebra wood.txt; echo "status $?"
status 1
```

`os.args` is the program's arguments, and `iter()` goes through them. `main` takes the first
itself, with `next()`, and the `for` then has the rest.

`os.stderr` is a second output, for complaints. A shell that sends the output to a file or to
another program leaves this one on the screen, so what's wrong is seen, and isn't taken for a
line that matched.

`main` has given back a `Result` until now: `Ok(())` ends a program with status 0, and an
`Err` prints it and ends with 1. For a grep that won't do, as 1 means "found nothing", and one
file that can't be read shouldn't stop it looking in the others. So this `main` gives back an
`ExitCode`, which is any status from 0 to 255: `success()` is 0 and `failure()` is 1. And it
keeps each file's error where it happened: it's a value, so `main` can write it to `err`, note
that something failed, and go on.

That leaves the `let _ =` in front of `err.line(..)`. `line` gives a `Result`, and `t` warns of
a `Result` that's dropped unlooked at, as an error in it would go unseen. Here there's nothing
left to do about one. If the complaint can't be written, there's nowhere to complain of that.
`let _ =` says so: it throws the value away, on purpose.

## What a function can reach

Look at what `main` did with `os`. It took `os.stdout` and `os.stderr` for itself. It took an
iterator over `os.args`. And it lent `os.fs` to `search_file`, with `out`. Those are *all* the
ways this program touches anything outside its own memory, and they're all in `main`, in
sight.

Now read the signatures.

`search` is handed one open file and the output. It can read that file to its end, and print.
It can't open another file: that takes an `Fs`, and it wasn't handed one. It can't complain on
`stderr`, read the arguments, or find out what time it is.

`search_file` is lent the `Fs`, so it can open files, any it likes. That's more, and its
signature says so.

This isn't a habit that the program keeps. There's nothing else it could do. T has no `print`
that works from anywhere, no function that opens a file given only its name. Reading the input
is a method of `Stdin`, opening a file is a method of `Fs`, and the only `Stdin` and the only
`Fs` there are came in `main`'s `os`. A function in want of one can't make it:

```rust,file=note.t
use std::io::Stderr;

/// Says `text` where complaints go.
fn note(text: &str) {
    let mut err = Stderr {};
    let _ = err.line(text);
}

fn main() {
    note("here");
}
```

```text
$ t check note.t
type error: `Stderr` is intrinsic: only its own functions make one or take one apart
 --> note.t:5:19
  |
5 |     let mut err = Stderr {};
  |                   ^^^^^^
```

`note` has to be handed its `Stderr`, like everybody else, and then its signature shows it.

It's worth a moment to see what this buys, as it costs a parameter here and there.

A signature is a bound on what a call can do. `search(&mut file, path, pattern, &mut out)`
reads `file` and writes `out`. Whatever is in its body, and in the bodies of everything that
calls, your other files are as they were when it returns.

It holds for code you didn't write. A library that's handed a `&str` and gives back a number
has computed something. It hasn't read your files on the way, as nobody lent it the `Fs`.

And it's why a test, which is handed no `os`, can't depend on the machine it runs on: every
function it can call is one that works from its arguments alone.

There's one door around this, for code that calls into C, and it's marked: chapter 10.

## Lines from anywhere

Two things are missing. With no file named, a grep reads its input, so that it can stand at the
end of a pipe. And `-v` asks for the lines that *don't* have the pattern.

Here's a `main` that does both, written as if `search` already could:

```rust,file=grep.t,part=use
//! grep: prints the lines of files that have a pattern in them.

use alloc::list::List;
use alloc::string::String;
use std::ExitCode;
use std::fs::{Fs, ReadFile};
use std::io::{Error, Stdin, Stdout};
```

```rust,file=grep.t,part=main
fn main(os: std::Os) -> ExitCode {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut err = os.stderr;
    let mut words = os.args.iter();
    let mut pattern = words.next();
    let invert = pattern == Some("-v");
    if invert {
        pattern = words.next();
    }
    let Some(pattern) = pattern else {
        let _ = err.line("usage: grep [-v] PATTERN [FILE...]");
        return ExitCode::new(2);
    };
    let keep = |line: &str| line.contains(pattern) != invert;
    let mut files: List<&str> = words.collect();
    if files.is_empty() {
        files.push("-");
    }
    let mut found = false;
    let mut failed = false;
    for path in &files {
        let result = if *path == "-" {
            search(&mut stdin, None, &keep, &mut out)
        } else {
            search_file(&os.fs, path, &keep, &mut out)
        };
        match result {
            Ok(any) => found = found || any,
            Err(e) => {
                let _ = err.line(&f"grep: {path}: {e}");
                failed = true;
            },
        }
    }
    if failed {
        ExitCode::new(2)
    } else if found {
        ExitCode::success()
    } else {
        ExitCode::failure()
    }
}
```

The files are gathered in a list, and if there are none the list gets `-`, which to a grep
means its input. For that one, `main` hands `search` the `stdin`, and no name to print, where
the others get their path. `if` gives a value, as it did in `sum_to`: `result` is whichever
`Result` the branch that ran came to.

`for path in &files` goes through the list without using it up, lending each value in turn.
The values are `&str`s, so `path` is a reference to one, a `&&str`. Handed to a function that
asks for a `&str`, it's looked through, as in the call of `search_file`. A comparison doesn't
look through, and nor does putting it inside something else, so those say it with a `*`:
`*path == "-"`, or `Some(*path)`.

```text
$ t check grep.t
type error: expected `ReadFile`, found `Stdin`
  --> grep.t:57:25
   |
57 |             search(&mut stdin, None, &keep, &mut out)
   |                         ^^^^^
```

`search` asks for a `ReadFile`, and `stdin` isn't one. They're different types, and it's no
accident of naming: a `Stdin` can't be opened or closed, and can be asked if it's a terminal.
But `search` uses neither's particulars. All it does with its input is `read_line`, and both
have that.

In chapter 6, `sort` asked one thing of its `T`, that it was `Ord`. `Ord` is a *trait*: a
name for something types can do, given as the signatures of the methods they must have. When
no trait says what you want, you write one:

```rust,file=grep.t,part=lines
/// Something that lines can be read from.
trait Lines {
    /// Reads the next line into `line`, and says if there was one.
    fn next_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc;
}

impl Lines for Stdin {
    fn next_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc {
        self.read_line(line)
    }
}

impl Lines for ReadFile {
    fn next_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc {
        self.read_line(line)
    }
}
```

The trait says what a `Lines` can do, and has no body. Each `impl Lines for` a type says how
that type does it, and here both hand on to the `read_line` they have. Now `search` can ask for
any type that's `Lines`, as `sort` asked for any that's `Ord`.

`Display`, which chapters 4 and 5 gave their own types, is a trait: `{e}` in a format string
works for any type with an `impl Display`. So is `Write`, in the first line of those impls: a
`W: Write` is anything text can be written to. And `Discard`.

That first line can be read now, as chapter 4 promised:
`fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e`. A trait can leave more
than methods for each type to fill in. `Write` leaves a type, `Error`, which is what writing
to that `W` gives when it fails, and an effect, `e`, which is what writing to it may do. An
output's `Error` is `std::io::Error`. A `String`'s is one that never happens, and its `e` is
`alloc`. So `fmt` says of itself: I fail as `w` fails, and I do what writing to `w` does, and
nothing more. That's why one `fmt` serves a `String::of` and an `out.line` alike.

A trait's method says its effects, where a function of your own may leave them to be worked
out. It's a promise made to code that will never see the bodies: `search` won't know which
type's `next_line` it's calling, only that it may ask for memory, `with alloc`, as a line has
to be put somewhere, and do nothing else.

## Which lines

The other thing `main` handed over was `keep`:

```rust
fn main() {
    let (pattern, invert) = ("wood", true);
    let keep = |line: &str| line.contains(pattern) != invert;
    assert(keep("She sells sea shells"));
}
```

That's a *closure*: a function written where it's wanted, with no name. Its parameters are
between the bars, and its body is the expression after them. This one takes a line and says
whether it's wanted: whether it has the pattern in it, or with `-v` whether it doesn't. (`!=`
of two `bool`s is true when they differ, so `invert` flips the answer.)

What a `fn` can't do and a closure can is use the variables around it. `pattern` and `invert`
are `main`'s, and the closure *captures* them: it takes along a reference to each, and is good
for as long as they are.

So `search` needn't know what makes a line wanted. It's handed something it can ask:

```rust,file=grep.t,part=search
/// Prints the lines of `input` that `keep` keeps, each after `name` if
/// there's one, and says if there were any.
fn search<L: Lines, F: Fn(&str) -> bool>(
    input: &mut L,
    name: Option<&str>,
    keep: &F,
    out: &mut Stdout,
) -> Result<bool, Error> {
    let mut found = false;
    let mut line = String::new();
    while input.next_line(&mut line)? {
        if keep(line.as_str()) {
            match name {
                Some(name) => out.line(&f"{name}:{line}")?,
                None => out.line(&line)?,
            }
            found = true;
        }
    }
    Ok(found)
}

/// Searches the file at `path`.
fn search_file<F: Fn(&str) -> bool>(
    fs: &Fs,
    path: &str,
    keep: &F,
    out: &mut Stdout,
) -> Result<bool, Error> {
    let mut file = fs.open(path)?;
    search(&mut file, Some(path), keep, out)
}
```

```text
$ t grep.t could wood.txt shells.txt
wood.txt:if a woodchuck could chuck wood?
wood.txt:if a woodchuck could chuck wood.
$ t grep.t -v wood < shells.txt
She sells sea shells
by the sea shore.
$ cat wood.txt | t grep.t As; echo "status $?"
As much wood as a woodchuck would chuck
status 0
```

`search` is generic twice over. `L` is where the lines come from, any type that's `Lines`. And
`F` is the closure's type. Every closure has a type of its own, which has no name, so a
function that takes one takes any `F` of the right kind: `Fn(&str) -> bool` is the trait of
what can be called with a `&str` and gives a `bool`. A `fn` of that shape is one too. It's
lent, `&F`, as `main` wants it back for the next file.

The closure is one more thing that `search` is handed, and it fits the rule of this chapter as
well as a file does. `search` can ask it about a line. What it has inside, `main` decided: a
pattern and a flag. Had `main` let it capture `out`, it could print; it didn't, and it can't.

## Tested as it's run

Chapter 5's transcript is made for a program like this, and shows one thing more. A run that
doesn't end with status 0 has the status as its last line, in brackets. The file is named as
the program is, `grep.run`:

```text,file=grep.run
The lines that have the pattern in them, each after its file's name.

  $ grep could wood.txt shells.txt
  wood.txt:if a woodchuck could chuck wood?
  wood.txt:if a woodchuck could chuck wood.

Those that don't, of what it's given to read.

  $ grep -v wood < shells.txt
  She sells sea shells
  by the sea shore.

Nothing found is status 1. A file that can't be read is 2, whatever was found in the others,
and so is no pattern.

  $ grep zebra wood.txt
  [1]
  $ grep sea shells.txt nothere.txt
  shells.txt:She sells sea shells
  shells.txt:by the sea shore.
  grep: nothere.txt: not found (os error 2)
  [2]
  $ grep
  usage: grep [-v] PATTERN [FILE...]
  [2]
```

What a run writes to where errors go is among its lines, where it came, as a terminal would
show it. And each run starts in the directory its transcript is in, so the files it names are
the ones beside it.

```text
$ t test grep.t
test grep.run:3: grep could wood.txt shells.txt ... ok
test grep.run:9: grep -v wood < shells.txt ... ok
test grep.run:16: grep zebra wood.txt ... ok
test grep.run:18: grep sea shells.txt nothere.txt ... ok
test grep.run:23: grep ... ok

5 passed; 0 failed
```

## The whole program

```rust,file=grep.t
//! grep: prints the lines of files that have a pattern in them.

use alloc::list::List;
use alloc::string::String;
use std::ExitCode;
use std::fs::{Fs, ReadFile};
use std::io::{Error, Stdin, Stdout};

/// Something that lines can be read from.
trait Lines {
    /// Reads the next line into `line`, and says if there was one.
    fn next_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc;
}

impl Lines for Stdin {
    fn next_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc {
        self.read_line(line)
    }
}

impl Lines for ReadFile {
    fn next_line(&mut self, line: &mut String) -> Result<bool, Error> with alloc {
        self.read_line(line)
    }
}

/// Prints the lines of `input` that `keep` keeps, each after `name` if
/// there's one, and says if there were any.
fn search<L: Lines, F: Fn(&str) -> bool>(
    input: &mut L,
    name: Option<&str>,
    keep: &F,
    out: &mut Stdout,
) -> Result<bool, Error> {
    let mut found = false;
    let mut line = String::new();
    while input.next_line(&mut line)? {
        if keep(line.as_str()) {
            match name {
                Some(name) => out.line(&f"{name}:{line}")?,
                None => out.line(&line)?,
            }
            found = true;
        }
    }
    Ok(found)
}

/// Searches the file at `path`.
fn search_file<F: Fn(&str) -> bool>(
    fs: &Fs,
    path: &str,
    keep: &F,
    out: &mut Stdout,
) -> Result<bool, Error> {
    let mut file = fs.open(path)?;
    search(&mut file, Some(path), keep, out)
}

fn main(os: std::Os) -> ExitCode {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut err = os.stderr;
    let mut words = os.args.iter();
    let mut pattern = words.next();
    let invert = pattern == Some("-v");
    if invert {
        pattern = words.next();
    }
    let Some(pattern) = pattern else {
        let _ = err.line("usage: grep [-v] PATTERN [FILE...]");
        return ExitCode::new(2);
    };
    let keep = |line: &str| line.contains(pattern) != invert;
    let mut files: List<&str> = words.collect();
    if files.is_empty() {
        files.push("-");
    }
    let mut found = false;
    let mut failed = false;
    for path in &files {
        let result = if *path == "-" {
            search(&mut stdin, None, &keep, &mut out)
        } else {
            search_file(&os.fs, path, &keep, &mut out)
        };
        match result {
            Ok(any) => found = found || any,
            Err(e) => {
                let _ = err.line(&f"grep: {path}: {e}");
                failed = true;
            },
        }
    }
    if failed {
        ExitCode::new(2)
    } else if found {
        ExitCode::success()
    } else {
        ExitCode::failure()
    }
}
```

## What this chapter used

- `Os` and its parts, and `ExitCode`: [`std/lib.t`](../std/lib.t). Arguments:
  [`std/env.t`](../std/env.t). Files: [`std/fs.t`](../std/fs.t), and [files](../docs/48-files.md).
- Traits, impls and bounds, and closures and what they capture: [closures and generic
  bounds](../docs/reference.md#closures-and-generic-bounds), in the reference.
- What a trait's method says of its effects: [effects](../docs/reference.md#effects).

## Exercises

1. Take the `let _ =` off one of the `err.line(..)`s. What does `t check` say, and what three
   things does it offer?
2. Add `-n`, which prints each line's number after the file's name, as `wood.txt:2:if a ..`.
   Which functions' signatures change, and which don't?
3. Add `-i`, which takes no notice of capitals. `c.to_ascii_lowercase()` is a `char`'s small
   letter: write `lower`, a text in small letters, and compare those. Beside it, only `main`
   should change.
4. Add `-c`, which prints how many lines of each file were kept and none of the lines. Does
   `search` still need its `out`? What does its signature say now of what it can do?
5. Give `Lines` a third type: a struct of your own that holds a `&str` and gives its lines one
   at a time. Then grep for the pattern in the pattern. A struct that holds a reference says
   for how long it's lent, with a name for that: `struct Text<'a> { rest: &'a str }`, and
   `impl<'a> Lines for Text<'a>`. Chapter 9 says what the `'a` is.
6. Write `count(fs: &Fs, path: &str) -> Result<usize, Error>`, the number of lines in a file,
   and say from its signature alone what a call of it can and can't have done.
