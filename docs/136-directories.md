# Step 136: directories, metadata and an exit status

Code: `Fs::read_dir`, `ReadDir`, `Entry` and `Kind`, and `Fs::metadata`,
`Fs::symlink_metadata` and `Metadata`, in `std/fs.t`; `ExitCode` in
`std/lib.t`; the runtime's `t_dir_*` and `t_metadata` in
`src/cgen/hosted.h`, and the interpreter's `Listing`, `os_read_dir` and
`os_metadata` in `src/interp.rs`; what `main` ends with in
`Checker::main_signature` (`src/check.rs`), `Gen::entry_body`
(`src/cgen.rs`) and `RunResult::status` (`src/lib.rs`).

The first part of a grep of T's (`backlog/grep.md`), the owner's test of
whether T is ready for real programs. A grep walks a tree of directories,
which std couldn't: step 48 gave files and left out "directories,
metadata, seeking: not needed yet". And it ends with 0 when it found
something, 1 when it found nothing and 2 when something failed, where
`main` could end only with 0, 1 and 101. This step gives a program both:

```rust
use std::io::Error;

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let fs = os.fs;
    let mut out = os.stdout;
    for entry in fs.read_dir(".")? {
        let entry = entry?;
        let m = fs.metadata(entry.name.as_str())?;
        out.put(&entry.name.as_str())?;
        out.put(&" ")?;
        out.line(&m.len)?;
    }
    Ok(())
}
// expect: B.txt 5
// expect: a.txt 4
// file: a.txt=one
// file: B.txt=two!
```

## What a directory holds

`fs.read_dir(path)` gives a `ReadDir`, an iterator of what the directory
holds, each a `Result<Entry, Error>`. An `Entry` is the entry's `name`,
a `String`, which is a name in the directory, not a path, and its `kind`,
a `Kind`: `File`, `Dir`, `Symlink` or `Other`, a device, a pipe or a
socket. The kind is the entry's own, as the operating system's `readdir`
says it without a second call: a symbolic link is a `Symlink`, whatever
it leads to, so a walk that doesn't mean to follow links doesn't.

The directory is read whole when it's opened (decision D1), and the
entries come in the order of their names' bytes (D2), without `.` and
`..`: `B.txt` before `a.txt`, as `B` is 66 and `a` 97. Whatever is
added to the directory or taken from it after isn't in the `ReadDir`;
an entry that went between being listed and its kind being found is left
out, as if it had gone a moment before.

Reading a directory is `with alloc`, as what it read is memory, and so is
going on to each entry, whose name is a new `String`. Dropping a
`ReadDir` frees what's left: nothing was written, so nothing is lost, and
it's `Discard`, as a `ReadFile` is.

A path to an entry is the directory's, a `/`, and its name. A walk is
that, by hand:

```rust
use alloc::string::String;
use std::fs::{Fs, Kind};
use std::io::{Error, Stdout};

/// Each file under `dir`, depth first.
fn walk(fs: &Fs, out: &mut Stdout, dir: &str) -> Result<(), Error> with alloc {
    for entry in fs.read_dir(dir)? {
        let entry = entry?;
        let mut path = String::from(dir);
        path.push('/');
        path.push_str(entry.name.as_str());
        match entry.kind {
            Kind::Dir => walk(fs, out, path.as_str())?,
            _ => out.line(&path.as_str())?,
        }
    }
    Ok(())
}

fn main(os: std::Os) -> Result<(), Error> with alloc {
    let mut out = os.stdout;
    walk(&os.fs, &mut out, ".") // expect: ./notes.txt
}
// file: notes.txt=1
```

## A name that isn't UTF-8

A `String` is UTF-8, and a name needn't be. Linux takes any bytes in a
name but `/` and `\0`; Windows' names are UTF-16, and may hold half of a
pair; macOS's file systems take only UTF-8. A name that isn't is an
error in its place among the entries, of kind `InvalidData` (since step
137 `InvalidFilename`, docs/137-t-grep-found.md), and the
`ReadDir` goes on after it (D3). The program knows which directory it
read, so it says so, with that path, and goes on to the next entry; a
grep ends with 2, as for a file it can't read:

```text
for entry in fs.read_dir(dir)? {
    match entry {
        Ok(entry) => ..,
        // `dir: stream did not contain valid UTF-8`
        Err(e) => failed(dir, e),
    }
}
```

It's never a name with `U+FFFD` in place of what isn't UTF-8, which
would open nothing, or another file, and never left out without a word.
It's the rule arguments and the environment keep (lemma A1 of
docs/47-io.md), checked where a name is read rather than before `main`,
as a directory is read after it starts. A path of bytes, beside `&str`,
to open such a file, comes once a program needs to.

An entry whose kind couldn't be found, as when the operating system's
`readdir` doesn't say and asking the entry fails, is an error in its
place too, with the operating system's failure.

## What a path is

`fs.metadata(path)` says what's at `path`: a `Metadata`, its `kind` and
its `len`, the bytes a file holds. It follows a symbolic link to what it
leads to, so it's never a `Symlink`, and a link that leads nowhere is
`NotFound`. `fs.symlink_metadata(path)` doesn't follow one: of a link,
it's a `Symlink` (D4). A directory's `len` is what the operating system
says, which differs from one file system to another and means little.

```rust
use std::fs::Kind;
use std::io::Error;

fn main(os: std::Os) -> Result<(), Error> {
    let fs = os.fs;
    let mut out = os.stdout;
    let m = fs.metadata("notes.txt")?;
    out.line(&(m.kind == Kind::File))?;                // expect: true
    out.line(&m.len)?;                                 // expect: 6
    out.line(&(fs.metadata(".")?.kind == Kind::Dir))?; // expect: true
    match fs.metadata("gone.txt") {
        Ok(_) => out.line(&"there"),
        Err(e) => out.line(&e), // expect: not found (os error 2)
    }
}
// file: notes.txt=hello
```

## The status a program ends with

`main` may give back a `std::ExitCode`, which says the status the
program ends with, any of 0 to 255: `ExitCode::new(2)`, or
`ExitCode::success()`, 0, and `ExitCode::failure()`, 1.

```rust
use std::ExitCode;

fn main(os: std::Os) -> ExitCode {
    let mut out = os.stdout;
    let found = os.args.len() > 0;
    let _ = out.line(&found); // expect: false
    match found {
        true => ExitCode::success(),
        false => ExitCode::new(1),
    }
}
```

| `main` | ends with |
| --- | --- |
| gives back `()` | 0 |
| gives back an `Err`, which it reports | 1 |
| gives back an `ExitCode` | its status |
| panics | 101 |
| fails at run time another way: out of memory, or of stack | 1, or the signal compiled |

So far as the operating system is concerned, a program that gives back 1
or 101 itself can't be told from one that failed, or panicked: each
program says what its statuses mean, as a grep does. `t run` and `t test`
end, and a transcript's `[2]` says (docs/132-transcripts.md), as the
program does, compiled or interpreted.

A test passes or fails, so it gives back `()` or a `Result<(), E>`, not
an `ExitCode`:

```rust,error
#[test]
fn ends() -> std::ExitCode { // error: a test gives back `()`, or a `Result<(), E>` whose error is reported, not `ExitCode`
    std::ExitCode::new(0)
}

fn main() {}
```

## What the checker trusts

| Intrinsic | Promise |
|---|---|
| `Fs::os_read_dir(path)` | `path` has no `\0`; gives a `ReadDir` holding what the directory held, read whole, or a failure |
| `Fs::os_metadata(path, follow, len)` | reads only `path`; writes only `*len`; gives a kind, or a failure |
| `ReadDir::os_next()` | touches no T memory; gives 0, or a name's length and its kind, or a failure |
| `ReadDir::os_name(buf)` | writes at most `buf.len()` bytes into `buf` |
| `ReadDir::os_close()` | frees what it read |

**Lemma D1 (a name is UTF-8, or an error).** The runtime gives a name's
bytes, and nothing about them is trusted: `String::from_utf8`, in std's
T, checked as any code is, makes the `String` of an `Entry`, or else the
`InvalidData` error. What the runtime promises is only that `os_name`
writes inside `buf`, as `ReadFile::os_read` does.

**Lemma D2 (no forged directories, each freed once).** Lemmas F1 and F2
of docs/48-files.md, for a `ReadDir`: it's an intrinsic type with no
fields, which only `os_read_dir` makes; it isn't `Copy`, and its
`os_close`, private, is called only by its `discard`, which takes it by
value. So what it read is freed once, and never read after. The
interpreter checks that each is dropped by the time `main` returns, as it
checks that each file is closed: a program that leaves one fails with
"directory leak".

**Lemma D3 (the same, compiled or interpreted).** A compiled program
reads a directory with `opendir` and `readdir`, its kind by `d_type`, or
`fstatat` not following a link where that says nothing; the interpreter,
with Rust's `read_dir` and `DirEntry::file_type`, which do the same. Both
leave out `.` and `..`, both leave out an entry gone by the time its kind
is asked, and both sort by the names' bytes, C by `strcmp` and Rust by
comparing `&[u8]`s, which are the same order. In tests, the interpreter's
files are in memory, in one directory, `.`, which holds them all, and a
compiled program is started in a directory holding the same files, so the
two list the same (docs/48-files.md).

The status is no promise of the runtime's: C's `main` returns an
`ExitCode`'s one field, a `u8`, and the interpreter's `t run` ends with
it.

## Tests

`tests/t/fs_read_dir.t` lists the in-memory directory, compiled in a real
one, before and after writing and removing a file, in the names' order;
goes through a `ReadDir` to its end and past it; and says what a file, a
directory and a path that isn't there are, and what a file read as a
directory, and a path with a `\0`, fail with. `fs_read_dir_dropped.t`
reads one 3,000 times, dropping each by its end, by `break`, unread, by
`return` and by `?`, which the interpreter's check of leaks sees.
`exit_code.t` ends with 3, which the compiled tests compare.
`err_fs_read_dir_alloc`, `err_fs_read_dir_next_alloc`,
`err_main_exit_code_result`, `err_test_exit_code` and the
`err_soundness_readdir_*` are what's refused.

`tests/cli.rs` walks a tree of the system's, compiled and interpreted,
which must print the same: files whose names sort `B` before `a` and a
name past ASCII last, a directory, symbolic links to a file, to a
directory and to nothing, a pipe, and a name that isn't UTF-8, on Linux
bytes and on Windows UTF-16 with half a pair, which ends it with 2; and
each status from 0 to 255, by `t run`, the interpreter and a built
program. `tests/runs/tree` is a `find` whose transcript has it walk its
directory and end with a grep's statuses, which `t test` runs both ways.

## What it doesn't do

- **Paths of bytes**, to open a file whose name isn't UTF-8: once a
  program needs one (D3).
- **Making, renaming and removing directories**, `create_dir`,
  `rename`, `remove_dir`; **times and permissions** in `Metadata`;
  **seeking** in a `ReadFile`: each once a program needs it.
- **A walk of a whole tree** in std, as Rust's `walkdir`: a grep walks
  its own, with its own rules for links and what's ignored.
- **`Result<ExitCode, E>`** from `main` (D5), and **`exit`** from
  anywhere in a program, which never comes: it would end the program
  with threads running, and with values that must be used up never used,
  so what a `JoinHandle` or a linear value promises wouldn't hold.

## Decisions

- **D1 (Claude's): a directory is read whole when it's opened,** into
  the runtime's memory, and handed out an entry at a time. One call that
  opens, reads and closes has no handle of the operating system's held
  between calls, so a program walking a deep tree holds none open, and
  no `EMFILE` waits at depth 250. And it's what sorting needs.
- **D2 (Claude's): in the order of the names' bytes.** The operating
  system's order is its file system's: ext4's is by a hash of each name,
  tmpfs's the reverse of when each was made. Sorted, a program prints
  the same on each, a transcript says one thing wherever it's run, and the
  interpreter's directory in memory and a compiled program's on disk list
  the same. Go's `os.ReadDir` sorts; Rust's `read_dir` doesn't. It costs
  comparisons of names already in memory, beside a system call for
  every few.
- **D3 (the owner's, 17 Dec, `backlog/grep.md`): a name that isn't
  UTF-8 is an `InvalidData` error in its place,** never a name with
  `U+FFFD` and never left out; a path of bytes once a program needs it.
- **D4 (Claude's): `metadata` follows a link, `symlink_metadata`
  doesn't,** as Rust's do, and POSIX's `stat` and `lstat`. One call that
  said both what a link is and what it leads to would fail for a link
  that leads nowhere, where a walk wants to know it's a link.
- **D5 (Claude's): `main` gives back an `ExitCode`, or `()` or a
  `Result<(), E>`,** not a `Result<ExitCode, E>`. A program that says its
  own statuses means something by each, a grep's 1 that it found
  nothing, which an error's 1 would say too: it reports its errors
  itself. A `u8`, as what `wait` gives of a status on Linux and macOS is
  its low 8 bits.
- **D6 (Claude's): `Entry` and `Metadata` are plain data, of exported
  fields,** as a terminal's `Size` is: there's nothing to keep of them.
  `ExitCode` keeps its `u8`, so that what it is can grow. It's in `std`,
  beside the `Os`, as docs/47-io.md named it.

## Exercises

1. Write `fn count(fs: &Fs, dir: &str) -> Result<u64, Error>`, the
   bytes of every file under `dir`. What does it do with a link to a
   directory above it, and how would you stop it?
2. A `ReadDir` reads the whole directory when it's opened. What does a
   program see of a file made while it goes through it? What would it
   see if each entry were read as it was asked for?
3. Why does `Entry` have a `kind`, when `fs.symlink_metadata` of its
   path would say the same? What would a walk of a million files cost
   without it?
4. A program gives back `ExitCode::new(101)`. What does `t test` say of
   a transcript of it, and what does a shell's `$?`? Should T refuse it?

## Reading

- Go's `os.ReadDir`, which sorts by name, and Rust's `std::fs::read_dir`
  and `DirEntry::file_type`, which don't, and say a link as a link.
- POSIX's `readdir`, and `d_type`, which Linux's and macOS's file systems
  fill in, and `DT_UNKNOWN`, where they don't.
- ripgrep's `ignore` crate, a walker of trees for a grep, on threads.
- The GNU grep manual, *Exit Status*; Rust's `std::process::ExitCode`.
