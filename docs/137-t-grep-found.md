# Step 137: what t-grep found

Code: the lengths' refinements in `core/slice.t`, `core/str.t`,
`alloc/raw.t`, `alloc/list.t` and `alloc/string.t`, and what the runtime
holds them to in `Gen::intrinsic_body` (`src/cgen.rs`); a
measure's result as a law in `Walk::measure_fresh` and `measure_law`
(`src/check/refine.rs`), `logic::in_range` and `freshen_obj`
(`src/check/refine/summary.rs`); `first`, `last`, `get` and `get_mut` in
`core/slice.t`, `core/array.t` and `alloc/list.t`; `to_digit` in
`core/char.t`; `Chars::as_str` in `core/str.t`; `invariant a, b` in
`Parser::invariant` (`src/parser.rs`); the note of a drop in
`dropped_later` (`src/borrowck/loans.rs`); `ErrorKind` in `core/io.t`,
`failure` in `std/io.t`, `t_io_fail` in `src/cgen/hosted.h` and
`io_failure` in `src/interp.rs`; and an empty list's values in
`Walk::values_held` and `holds_some` (`src/check/refine/targs.rs`).

A step of what a program found, as step 62 was of t-chess's and step 71
of t-metal's: t-grep, a grep of T's, the owner's test of whether T is
ready for real programs, and t-libs' `regex`, which it searches with.
Eight gaps, each small, from their `FRICTION.md`s and from timing the
grep (`backlog/grep.md`). The first is the one each of them met:

```rust
/// The place after the match at `i`, which may be the end.
fn after(hay: &[u8], i: { i: usize | i <= hay.len() }) -> usize with {} { i + 1 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&after(b"grep", 4)) // expect: 5
}
```

`i + 1` could overflow, as far as the checker knew: a slice's `len()` was
any `usize`, and `i` may be it. `regex`'s VM stepped on only while `pos <
hay.len()` and took the end apart; t-grep's `-w` broke out of its loop
rather than take `m.end + 1`; and the timing's own scan was refused `i +
j` of an `i < s.len()` and a `j < lit.len()`.

## A length is at most the greatest `isize`

A slice's, a `str`'s, a list's and a `String`'s `len()`, a list's
`capacity()` and a `RawBuf`'s `cap()` are now `{ n: usize | n <=
greatest::<isize>() }`, as Rust's slices are at most `isize::MAX` bytes. So one more than a
length fits a `usize`, and so does the sum of two:

```rust
fn both(s: &[u8], t: &str) -> usize with {} { s.len() + t.len() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&both(b"ab", "cde")) // expect: 5
}
```

**What zero-sized values may do**, which the backlog left to the step:
there are none. Every value takes a byte of memory or more: `()` is a
byte, as is a struct of no fields and an array of none, which C gives a
member of a byte (`t_unit`, and `uint8_t _` in `Gen::define`), though
`size_of` counts it as 0 (lemma S of docs/113-plain.md). So `n` values
take `n` bytes at least, and the most memory there is, the greatest
`isize` of bytes, holds no more values than that. Rust has zero-sized
types, and so a `Vec<()>` of `usize::MAX`; T doesn't, and its lengths
are what memory holds.

> **Lemma L1 (a length is at most the greatest `isize`).** Every
> slice, `str`, list and `String` a program has holds at most
> `greatest::<isize>()` values, and a `RawBuf`'s `cap()` is at most it.

Where a slice comes from, it holds:

- An array's: its bytes are at most the greatest `isize`, by lemma A7 of
  docs/22-arrays.md, and each value takes one.
- A `RawBuf`'s, a list's or a `String`'s: `RawBuf::new` and `grow` abort,
  "out of memory", where `cap * sizeof(T)` would be more than C's
  `PTRDIFF_MAX`, where they aborted only past `UINT64_MAX`. A `usize` of
  slots times a value's bytes, a C `uint64_t`, also wrapped on a 32-bit
  machine before its test; now it can't, as the test divides.
- `Ptr::slice` and `slice_mut`, which unsafe code calls with a `Ptr` and
  a length: the runtime checks the length times the size is at most
  `PTRDIFF_MAX`, and stops the program as for a null `Ptr` where it isn't.
  Their `# Safety` says it too, which no caller could break without the
  memory to hold it.
- A program's arguments and environment, and what the runtime reads:
  memory the operating system gave, as long as it is.
- A sub-slice, `split_at`, `cut`, `slice`: shorter than what it's of.

A `RawBuf` of the interpreter's holds at most 2^20 slots, so it never
makes one too long, and its `len` intrinsics' refinements are checked as
it runs, as every intrinsic's are.

### A measure's result, a law

`len` is a measure: where its body isn't seen, as a slice's, an
intrinsic, or a list's outside `alloc::list`, `l.len()` is a variable of
the logic, one for each object (docs/21-measures.md), which was known to
be a `usize` and no more: what a measure's result's refinement said was
proved of its body, and then not said of its variables. Now it's said of
each, as a law, which no path forgets (`Walk::measure_fresh`): a
refinement is a fact of every value the measure gives, as its body is
checked to give it, and an intrinsic's is trusted.

> **Lemma L2 (what a measure gives).** Where a measure `m` is a
> variable, `x` for `m` of an object, what `m`'s result's refinement
> says of `x` holds: it's proved of `m`'s body, or trusted of an
> intrinsic, of every value it gives, and it names nothing else, so it
> holds whatever else is known.

It names nothing else because it can't: a measure's result can't name
`self`, or any parameter, as there's none where it's a variable to say
it of (`Checker::measure_result`):

```rust,error
struct Pair { a: u8, b: u8 }

impl Pair {
    #[measure]
    fn least(&self) -> { r: u8 | r <= self.a } {
        if self.a < self.b { self.a } else { self.b }
    }
}

fn main() {
    let _ = (Pair { a: 1, b: 2 }).least();
}
// error: a measure's result can say only what holds of every value it gives, so `least`'s can't name `self`
```

A loop's summary, which gives each measure of what the loop changes a new
variable at its head, says it of each new one too (`freshen_obj`), and so
does a join of two branches' measures. A bound, as `n <=
greatest::<isize>()`, isn't a law but the variable's range
(`logic::in_range`): every length is in the logic, and a law naming
`size`, the variable of the greatest `isize`, joined every length to it,
and so every fact of a length to every other, which took a golden test's
proof of `jj + TILE` past its limit of 400 constraints. A range is read
only by what names the variable. And what a variable's range says
already isn't said again.

Each program of the tests that checked still does, and some prove more:
`docs/58-tuples.md`'s `main` and `docs/59-lends.md`'s `drain` don't say
`with panic` any longer, as the sum of two lengths can't overflow.

## Small things

**`first` and `last` say the length.** Each gives a `Some` exactly when
there's a value: `{ r: Option<&T> | r.is_some() == (self.len() > 0) }`,
as `pop`'s does. `get` and `get_mut`, a slice's, an array's and a
list's, say `r.is_some() == (i < self.len())`. t-grep's `ignore.t` had
asked `s.len() == 0` first, then taken `tail[0]` of a `split_at`:

```rust
fn tail(s: &[u8]) -> u8 with {} {
    match s.last() {
        Some(_) => s[s.len() - 1],
        None => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&tail(b"ab/")) // expect: 47
}
```

`first`, `last`, an array's `get` and a list's are T, checked; a slice's
`get` and `get_mut` are intrinsics, whose refinements are trusted, below.

**`to_digit` says what it gives**: `Option<{ d: u32 | d < radix }>`, so
`n * 10 + d` of a digit of base 10 is at most `n * 10 + 9`. Its body is
checked to give it. `regex`'s parser had a `digit` of its own.

**`Chars::as_str`**, what's left of the string, as Rust's: t-grep's
`-j4` wants what's after the `j`.

```rust
fn value(arg: &str) -> &str {
    let mut c = arg.chars();
    let _ = c.next();
    let _ = c.next();
    c.as_str()
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&value("-j4")) // expect: 4
}
```

Its length is `self.most()`, what the iterator says it has left, at most.

> **Lemma C1 (`as_str` is UTF-8).** A `Chars`'s `bytes` are a `str`'s,
> and a character starts at its `at`, or it's their end: so the bytes
> from `at` on are UTF-8.

`Chars`'s fields are private to `core::str`, where `chars` makes one at
0, and `next` alone moves `at`, to `decode`'s `next`, which is after the
character that starts at `at`, as `decode` reads one of valid UTF-8
whole. So `as_str`'s `from_utf8_unchecked` is given UTF-8, which is what
it asks. It's the type's invariant, said in its docs, which `as_str`'s
`SAFETY` comment names.

**`invariant a, b`.** Two invariants were `invariant a invariant b`, and
a comma was "expected `{`, found `,`", where `ensures` takes one. Now
`invariant` takes clauses with commas between, and one after the last,
each with its own `where` if it has one:

```rust,unformatted
fn count(s: &[u8]) -> usize with {} {
    let mut i: usize = 0;
    let mut n: usize = 0;
    while i < s.len() invariant i <= s.len(), n <= i {
        if s[i] == b'a' {
            n = n + 1;
        }
        i = i + 1;
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&count(b"banana")) // expect: 3
}
```

`t fmt` writes each clause after an `invariant` of its own, as it did, so
nothing written before formats differently (D3).

## A note that names the drop

Moving a value out while it's borrowed is refused, and where what keeps
the borrow is a drop, a value that may call a `discard` holding the
reference, the error notes which value's. t-grep's, before it had a
`search` function, noted `{for}`, a `for` loop's iterator, which was
dropped before the move, and with `free_with` in its place, `printer`,
which holds no reference: it should have named `walk`, which held
`&shared` to the end. Cut down to `Walk`, `shared` and a method, it did.

The note took the first drop, by where it is in the function, of those
the loan's region holds. But the region holds every point between the
loan and its last use, a drop that keeps it or not: a drop before the
move, or of a value that can't hold the reference, is in it only as it's
between. Now the note takes a drop after the move, where it may still
hold the reference, of a value whose type has a region the loan's
outlives, the regions its points flow into (`dropped_later`):

```rust,error
use alloc::list::List;

struct Shared { n: u8 }

impl Shared {
    fn into_n(self) -> u8 {
        let Shared { n } = self;
        n
    }
}

#[derive(Discard)]
struct Walk<'a> { s: &'a Shared, l: List<u8> }

fn main() with alloc {
    let shared = Shared { n: 1 };
    let sh = &shared;
    let mut uses = List::new();
    uses.push(sh);
    for u in uses {
        let _ = u.n;
    }
    let walk = Walk { s: sh, l: List::new() };
    let seen: List<u8> = List::new();
    let _ = shared.into_n();
    let _ = walk.s;
    let _ = seen.len();
}
// error: `walk` is dropped here, which may call a `discard`
```

It's a note: what's refused is the same.

## What an `Error` says

An `Error`'s kind alone said its words, and one of the operating
system's with no kind of its own was `Other`, "input/output error". So
`tgrep x ok/a.txt/z` said `ok/a.txt/z: input/output error (os error
20)`, where ripgrep says "Not a directory (os error 20)", and `read_dir`
of a link to itself the same of `ELOOP`. Each is a kind of its own now,
with Rust's names, and words of core's (D1):

| `ErrorKind` | Words | From |
|---|---|---|
| `InvalidInput` | invalid input | `EINVAL` |
| `NotADirectory` | not a directory | `ENOTDIR` |
| `IsADirectory` | is a directory | `EISDIR` |
| `DirectoryNotEmpty` | directory not empty | `ENOTEMPTY` |
| `ReadOnlyFilesystem` | read-only file system | `EROFS` |
| `FilesystemLoop` | too many levels of symbolic links | `ELOOP` |
| `StorageFull` | no space left | `ENOSPC` |
| `QuotaExceeded` | quota exceeded | `EDQUOT` |
| `FileTooLarge` | file too large | `EFBIG` |
| `ResourceBusy` | resource busy | `EBUSY` |
| `ExecutableFileBusy` | executable file busy | `ETXTBSY` |
| `InvalidFilename` | invalid file name | `ENAMETOOLONG`, a name that isn't UTF-8 |
| `OutOfMemory` | out of memory | `ENOMEM` |
| `Other` | other error | any other |

The number follows, as before: `not a directory (os error 20)`. A name in
a directory that isn't UTF-8 is `InvalidFilename`, "invalid file name",
where it was `InvalidData`, "stream did not contain valid UTF-8", which
is of a stream. `Other` comes last, so a kind added later goes before
it, and a program that matched every kind lists the new ones.

> **Lemma K1 (the same, compiled or interpreted).** A compiled program
> and the interpreter give the same kind of the same failure, and so the
> same words.

C's `t_io_fail` and the interpreter's `io_failure` map the same
numbers to the same places in the enum. On Linux and macOS the
interpreter reads the system's number, `raw_os_error`, with `libc`'s
names for it, as C reads `errno`; on Windows, where Rust's number is the
system's own and not C's, it reads Rust's `ErrorKind`, which has each of
these kinds but `FilesystemLoop`, not stable in Rust, which is `Other`
there. Its in-memory files, which tests read, fail with the number
a system would give: `ENOENT` for what's not there, `ENOTDIR` for a file
read as a directory. A number a system's C has no name for is left out
there (`#ifdef`), as that system never gives it.

## An empty list's values

`regex`'s threads at a place are those that started no later, `{ s: usize
| s <= at }`, and its `Threads::clear` empties them to start again
further on:

```rust
use alloc::list::List;

#[derive(Discard)]
struct Threads { at: usize, items: List<{ s: usize | s <= at }> }

fn clear(t: &mut Threads, at: usize) with {} {
    t.items.clear();
    t.at = at;
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut t = Threads { at: 5, items: List::new() };
    t.items.push(3);
    clear(&mut t, 0);
    out.line(&t.items.len()) // expect: 0
}
```

`clear` ensures `len() == 0`, but what's proved of a list's values isn't
proved again of none, so `t.at = at` was refused: `s <= at` of each
thread, of the new `at`. And `regex` made its lists of threads anew for
each search, as one of another type, kept in its `Cache`, couldn't be
taken to be them.

A list or a deque that's empty holds no values, so it has every
refinement of them. Where a refinement of a value's type arguments is
proved, of a list's values it's proved only where its `len()` isn't 0
(`Walk::holds_some`): each of what's known of them is a case under `0 <
l.len()`, as a field of an enum's variant is a case under its tag
(docs/53-refined-type-arguments.md). Where the logic knows `l.len() == 0`,
no case holds, and what's to be proved of them is:

> **Lemma E1 (an empty list's values).** A `List<T>` or a `Deque<T>`
> whose `len()` is 0 holds no `T`.

A list's values are the first `len()` of its buffer, and a deque's
`len()` of its ring, by their invariants (`alloc/list.t`,
`alloc/deque.t`); the rest of the slots hold none, as `pop` moves one
out, and so `discard` drops no more. It's said of these two, which hold
their values only so, by name (`HOLD_BY_LEN`): a type of a program's
might count one thing and hold another.

It's only where a refinement is proved: not what's declared of a place,
which what's written there later must keep, so a `&mut` to an empty list
can't be lent where more may be pushed than its place lets. And not what
a call, a `let` or a join of branches takes the values to be (D4).

## What the checker trusts

| Intrinsic | Promise |
|---|---|
| `<[T]>::len()`, `<str>::len()` | at most `greatest::<isize>()`, as what holds it is in memory (L1) |
| `<[T]>::get(i)`, `get_mut(i)` | a `Some` exactly where `i < self.len()` |
| `Ptr::slice(n)`, `slice_mut(n)` | stop the program if `n` values of `T` would take more than `PTRDIFF_MAX` bytes |

**Lemma L1** rests on the runtime: `RawBuf`'s allocation and growth,
and `Ptr::slice`'s check, in `src/cgen.rs`, each a test of a C
`uint64_t` against `PTRDIFF_MAX` divided by the size, which can't wrap.
`tests/t/err_oom_rawbuf_new.t` asks for a buffer of `greatest::<usize>()`
`i64`s. On a 64-bit machine glibc's `malloc` refuses more than
`PTRDIFF_MAX` bytes already, so a buffer of the greatest `isize` `u16`s
ran out of memory before too: what changed is on 32-bit machines, where `n *
sizeof(T)` of a `uint64_t` no longer passes `size_t`'s 32 bits, wrapped,
to `malloc`.

## Tests

`len_at_most_isize.t` adds one to a length and two lengths, of a slice,
a list, a `String` and a `str`: through a loop that changes the list;
where two branches meet, one of which made a list nothing measured; and
of a measure's refined result of another module's, one whose law isn't a
bound read after a closure that asked it. `first_last_say_len.t`,
`to_digit_below_radix.t`, `chars_as_str.t` and `invariant_comma.t` are
the small things, `invariant_comma.t` with a comma after the last clause
and one with a `where`. `empty_list_any_refinement.t` empties a list and
a deque and takes them to be of anything, takes a list of `usize` to be
`Threads`'s, as `regex`'s `Cache` does, and gives it back.
`fs_read_dir.t` reads a file as a directory, `not a directory (os error
20)`. `tests/cli.rs` walks a tree of the system's, compiled and
interpreted, which print the same: a link to itself, `too many levels of
symbolic links (os error 40)` on Linux, and a name that isn't UTF-8,
`invalid file name`.

What's refused: `err_measure_result_names_self.t`,
`err_invariant_comma_unproved.t`, a clause after a comma that doesn't
hold, `err_emptied_in_a_branch.t`, a list emptied on one path only, and
`err_drop_note_names_holder.t`, whose note names `walk`, not `early`, a
`Walk` dropped before the move, nor `seen`, after it, which holds no
reference.

Each was run without its part and failed: each length's refinement, a
slice's, a `str`'s, a list's, a `String`'s and a list's `capacity`; the
law of a measure's result where it's first a variable, in a closure's
summary, at a join, and of an object found equal to another
(`same_measures`); `measure_result`; `get`'s, `get_mut`'s and `last`'s
refinements; `to_digit`'s; the comma; each of the note's two new
filters; and `holds_some`.

## What it doesn't do

- **An empty list's values, known.** What a join of branches knows of
  the values of a list empty in one is what it was given, so `if
  l.len() == 0 { Some(l) } else { None }` isn't taken to be an
  `Option<&List<{ s: usize | s == 7 }>>`; `let r: &List<{ s: usize | s
  == 7 }> = l;` in the branch is (D4).
- **`split_at`'s `Option` saying when it's `Some`**, as `get`'s does:
  once a program needs it.
- **A length of `isize` for lists of values that take no memory**, which
  T doesn't have.

## Decisions

- **D1 (Claude's): an error's words are core's, by kinds of their own,**
  Rust's, not the system's `strerror`, which part 7 offered too. A kind
  keeps an `Error` 8 bytes, a kind and a number, where the system's
  words would be a `String` in each, allocated where a failure is; and
  it's the same words on Linux, macOS and Windows, compiled or
  interpreted (K1), which golden tests and t-grep's transcripts can say.
  The kinds are Rust's, which a program can match on, and so is the
  number after them. What's no kind here is `Other`, "other error", as
  Rust's `Other` says, where "input/output error" was `EIO`'s words.
- **D2 (Claude's): a length's bound is the greatest `isize`'s, not a
  machine's memory,** as Rust's. It's what C's `ptrdiff_t` lets a
  pointer's difference be, and it's in the logic already, as `size`.
- **D3 (Claude's): `t fmt` writes each invariant after its own
  `invariant`,** as before, the comma being for what's written by hand:
  so no program's formatting changes, and t-fmt, which formats T as `t
  fmt` does, reads the comma and writes the same.
- **D4 (Claude's): an empty list has every refinement only where one is
  proved of it,** not in what's known of its values at a call, a `let`
  or a join, which instantiate type parameters with what's known, and
  which every check reads: a case under its `len()` for each list there
  would cost a measure's variable in each, where no program has needed
  it.
- **D5 (Claude's): of `List` and `Deque` by name.** A type that holds
  its values only where its `len()` isn't 0 could say so, with an
  attribute of its own, once one of a program's does.

## Exercises

1. `Vec<()>` in Rust can hold `usize::MAX` values. What would T have to
   give up for its `len()` to be at most the greatest `isize` with a
   type that takes no memory?
2. `l.len() + m.len()` fits a `usize`. Does `l.len() + m.len() + 1`?
   What about `2 * l.len()`?
3. A measure `fn size(&self) -> { n: usize | n <= self.cap }` is
   refused. Why couldn't the checker say what it says where the measure is
   a variable? What could it say instead?
4. Why does `ErrorKind::Other` come last? What happens to a program that
   matched every kind when a new one is added?
5. A `Map<K, V>` with no keys holds no `V`. What would `holds_some` need
   to know to say so, and what would go wrong if a map's `len()` counted
   something else?

## Reading

- Rust's `std::io::ErrorKind`, its `NotADirectory`, `IsADirectory` and
  the rest, stable since 1.83, and its `Vec`'s capacity, at most
  `isize::MAX` bytes.
- The C standard's `ptrdiff_t` and `PTRDIFF_MAX`, and POSIX's `errno`
  names.
- ripgrep's messages, which t-grep's are compared to.
