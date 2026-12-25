# Step 144: examples that work

Code: `src/examples.rs`, which finds the examples and runs them;
`load::load_example` and `parser::parse_example`, which make a program of
one; `run_examples` in `src/lib.rs`, which `t test` calls;
`Docs::comments` in `src/api.rs`; `said_why` in `src/safety.rs`, which looks
for a `// SAFETY:` in an example's lines; and the examples themselves, in
`core`, `alloc` and `std`.

What `t doc` says of a function is a signature, which is checked, and a
comment, which is read by nobody until somebody trusts it. A comment's best
part is an example, and nothing ran those. So they were wrong: eleven of
t-libs' packages have one, marked as text, and run as they stood, all eleven
failed. In most the first thing missing was a `use`, the line a reader needs
most.

Now `t test` of a library checks and runs them:

```rust
/// Sides of squares, each at least 1.
#[derive(Copy, Discard)]
export struct Side { n: u64 }

impl Side {
    /// One `n` long.
    ///
    /// ```
    /// use shapes::Side;
    ///
    /// assert_eq(&Side::new(3).area(), &9);
    /// ```
    export fn new(n: { n: u64 | n > 0 }) -> Side { Side { n } }

    /// How much a square of it covers.
    export fn area(self) -> u64 with panic { self.n * self.n }
}
```

```text
$ t test shapes/
test shapes/lib.t:8: shapes::Side::new ... ok

1 passed; 0 failed
```

## What an example is

A code block in the doc comment of anything a library exports: what `t doc`
shows of it. A block is T's unless its fence says it's something else, so a
bare ```` ``` ```` is an example, and ```` ```text ```` and ```` ```sh ````
aren't. ```` ```t ```` and ```` ```rust ```` are as bare.

That makes being checked what happens when nobody thinks of it. The other
way round, a mark for what's to be checked, would have left t-libs' eleven
as they were.

So a word that would turn the check off is an error, and not taken for
another language's name: `no_run`, `ignore` and the rest of rustdoc's, which
whoever comes from Rust may well write.

```text
syntax error: `no_run` means nothing here: an example whose `main` takes the `Os` is checked and not run, and what isn't one starts with ```` ```text ````
 --> shapes/lib.t:8:12
  |
8 |     /// ```no_run
  |            ^^^^^^
```

And no line is hidden from the reader. Rustdoc leaves out one that starts
with `# `, mostly for the `use`s, which `t test` says to show.

## What it's checked as

Each example is a program of its own that depends on the library. It sees
what the library exports and nothing else, and says where each name comes
from, as whoever copies it will have to. An example that calls something
that's `pub`, there for the library alone, is refused, as it should be: no
reader could do that.

The library is called what its directory is, `shapes`, with `_` for `-`, as
a `t.toml` that depends on it most likely does. What the library itself
depends on can be used too, by the names its own `t.toml` has, since an
example of a library of graphs may need the one of random numbers. So can
all of `core`, `alloc` and `std`, even if the library does without: its
callers may not.

Most examples are a few statements, and they needn't say `fn main`:

1. Items come first: `use`s, functions, types.
2. If statements follow, they're the body of a `fn main()`.
3. With a `main` of its own it's a whole program, and statements after it
   are an error.
4. With items alone there's nothing to run, and it's checked.

An example is run if its `main` takes nothing. It passes as a test does,
unless it panics, aborts, gives back an `Err` or ends with a status that
isn't 0. A `main` that takes the `Os` may read a file that isn't there or
wait for a line, so it's checked and not run, and `t test` says that:

```text
test shapes/lib.t:27: shapes::draw ... checked
```

That's a rule and not a mark, and in T it can be one. What a program does to
the world it does through the `Os`, so an example that doesn't take it can
be run anywhere, as often as anyone likes. A library that calls C can do more
than that, as t-libs' `cuda` does, which needs a GPU: its example prints what
it worked out, so it takes the `Os`, and is only checked.

## What it prints

An example says what's so with `assert_eq`, as a test does. T's own docs
have another way, `out.line(&x)?; // expect: 3`, and Rust's have `// 3`
after an expression, which nothing reads. A comment that means something
would be shorter. But one written slightly wrong, `// 3?` or `//=> 3`,
would be a comment again and pass, and a reader couldn't tell which kind
they were looking at.

An error is said where the example is written, in the comment:

```text
--- shapes/lib.t:8: shapes::Side::new
type error: `Side` has no method `aera`; it has `area`
  --> shapes/lib.t:11:33
   |
11 |     /// assert_eq(&Side::new(3).aera(), &9);
   |                                 ^^^^
   = help: write `area`
```

The sources of a program are laid end to end, and a place is an offset into
them. An example's program has the library's whole file as its first, and
its tokens are given the offsets where they're written, line by line. So
errors, warnings and a panic as it runs all say the right line with nothing
translated afterward, and so does the C that's compiled from it.

Warnings count, for `--deny-warnings` too, but for unused items: an example
that shows how a type is declared may well leave it at that.

## What it costs

`t check` doesn't look at examples, and takes as long as it did. `t test`
of a library checks each on its own, the library with it, though of the
library's functions only those it reaches in full; up to eight are checked,
compiled and run at a time. The libraries' own 90 examples take 1.2 seconds
in the interpreter, all told, and 3.8 compiled.

## The libraries' examples

`core`, `alloc` and `std` had three, marked as text. They now have one for
each of the things a reader is likeliest to look up: `List::push`,
`Map::entry`, `str::split`, `Ord`, `Mutex`, reading a file by lines.
`tests/api.rs` checks them all, runs those that can be, and asks that they
have no warnings and are formatted as `t fmt` would.

## What it doesn't do

- **Examples of what's refused.** T's own docs have `// error:`, as much of
  T is in what it doesn't accept. An example can't be one of those yet:
  mark it `text`.
- **Examples that panic**, as `#[test(panics)]` is a test that does.
- **Format them.** `t fmt` leaves a comment as it is.
- **Check a library once** for all its examples. Each checks it again, which
  for a library of 10,000 lines would be most of the time taken.
- **Look at a program's comments**, or at those of what isn't exported. They
  can have code in them, and it isn't checked.
- **Blocks between `~~~`**, or by indentation alone. They're shown, and not
  checked.

## Decisions

- **D1: a block is an example unless it says otherwise.** What's forgotten
  is then checked.
- **D2: an example is a program outside the library**, not one inside its
  module, where the `use`s could be left out. Those are what's worth
  showing.
- **D3: what takes the `Os` isn't run**, with no mark to say so.
- **D4: `assert_eq`, and no comments that mean something.**
- **D5: no hidden lines.** What an example needs in order to work, its
  reader needs too.
- **D6: `t test` runs them, and `t check` doesn't.** A mistake in an example
  isn't one in the library, and `t check` is what an editor waits for.

## Exercises

1. `Side::area` panics where the square doesn't fit. How would an example
   show that? What would `t test` have to be told for it to pass, and where
   could that be written so that a reader sees it too?
2. `use shapes::*;` could be put at the top of every example by `t test`.
   What would a reader who copies one see?
3. An example whose `main` takes nothing may still loop for good. What
   could `t test` ask of its `main`, so as to run only those that end
   (docs/138-ends.md), and which examples above would it then not run?
4. The `t.toml` of a library in `shapes/` calls another one `shapes`. What's
   `use shapes::Side;` in an example, and what in the library itself?
5. Give an example a `static` that it writes to. Why can't the next one see
   what it wrote?

## Reading

- The rustdoc book, *Documentation tests*: how `# ` lines, `no_run` and
  `should_panic` came to be, and what each is for.
- Python's `doctest`, which compares what a session prints, and its page on
  what makes those break.
- Go's `Example` functions: examples kept beside the tests, as code, and
  shown in the docs from there.
