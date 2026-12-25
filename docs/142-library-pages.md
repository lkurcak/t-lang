# Step 142: the library, from its doc comments

Code: `src/api.rs`; `load::as_written` in `src/load.rs`; `fn_shown`,
`type_shown` and the heads of traits and impls in `src/pretty.rs`; `t doc`
in `src/main.rs`; and the site's part in `scripts/site.py`.

Nearly everything that `core`, `alloc` and `std` export has a doc comment,
and there were two ways to read one: hover over a name in an editor, or
open the library's file. Whoever had neither guessed, and most guess from
Rust. The book's appendix D is what a first program needs, the reference is
of the language, and neither says what `Iterator` has.

`t doc` says it, in the terminal:

```text
$ t doc List::push
alloc::list::List::push

fn push(&mut self, v: T)
with alloc if self.len() == self.capacity() ends
ensures
    self.len() == old(self.len()) + 1,
    self.capacity() >= old(self.capacity())

    Puts `v` at the end. When there's no room, it doubles the buffer
    first, which moves its values somewhere new: so it allocates only
    then. A list as long as a `usize` can count has no room, and its
    buffer can't double, which aborts, as running out of memory does.
```

And `t doc --out dir` writes a page of Markdown for each module, which the
site has beside the book and the reference: `library/alloc/list.html#List.push`.
Both do the same for a library of one's own, `t doc shapes/ Side`.

## What a signature says

A declaration is shown as it's written, by the printer that `t fmt` uses,
less what's nobody else's business: a function's body, the fields that
aren't exported (`..` stands for them), `export` itself, `#[intrinsic]`,
and the `mut` of a parameter. What's left is a contract and its effects,
which in T is most of what a reader needs. `push` above says when it
allocates and that it ends, and its comment has only to say why.

So `t doc` reads the program as written, before anything is worked out of
it, and that's enough. Effects are inferred only of what isn't exported: an
exported function with no `with` may have none, so nothing's missing from
what it says. It takes 0.07 seconds, as it checks nothing.

## What a name means

`t doc push` finds everything called that. A path is looked up in three
ways, the first that finds something:

1. as the path where it's exported, `alloc::list::List::push`;
2. as a program would write it, by the checker's own resolver:
   `std::io::Error` is `core::io::Error`, which `std::io` exports again;
3. as the end of a path, with anything left out between: `List::push`,
   `slice::sort` for `core::slice::[T]::sort`.

What's exported again somewhere else has one entry, where it's written, or,
if the module it's in isn't exported, where the first `export use` puts it.
`core::float::ParseFloatError` is written in a module `dec` that nobody else
can name.

A name that isn't there gets what an unknown name gets in a program since
0.147.1: `HashMap` is told of `alloc::map::Map`, and `tirm` of
`core::str::str::trim`.

## Links

Doc comments put names in backticks, and say nothing of where they are. On a
page, `` `Side::new` `` in a comment becomes a link if it names something
that has a page, looked up as the module it's written in would, and first in
the type or the trait whose method it documents: `` `len` `` in a comment of
`List`'s is `List::len`. Three things aren't linked:

- a function's own parameters, and its own name: `` `n` `` in a comment of
  `new(n: u64)`;
- a name that was a link already in the same comment, as a paragraph full of
  links is hard to read;
- a name that means nothing there. It could be a mistake, or a word of the
  comment's own, and `t doc` can't tell.

Guessing would make some links wrong, so nothing is guessed: `` `min` `` in a
comment isn't linked just because one thing somewhere is called that. Names
are looked up by the resolver that the checker uses, so a link says what the
name would mean if the code were there.

## Kept true

`tests/api.rs` goes through every line of the libraries that starts with
`export`, and asks for one entry on one page whose link to its source is that
line. It asks each entry for a doc comment, and found four that had none:
`f32`, `f64`, and `Try`'s two types. So something new that's exported with
nothing said of it fails the tests. And every link must go to a heading that's
there.

`tests/api/shapes` is a small library with one of everything: private fields,
renamed exports, a sealed trait, a dependency's trait. What `t doc` shows of
it is kept in `tests/api/shown.txt`, and its pages in `tests/api/pages`.

The site is built by a pull request that changes the libraries, and names of
design notes in their comments, `docs/41-threads.md`, are links there. One
that isn't there fails it.

## What it doesn't do

- **Contracts of an impl's own.** An impl's method may promise more than its
  trait asks, and only its comment is shown, under the impl.
- **Links in a signature.** Code can't have them in Markdown, so the types it
  names are listed below it, "See `Range`", but for the prelude's.
- **A program's own functions.** A program exports nothing, so
  `t doc main.t push` looks in what it depends on and in the libraries.
- **Run the examples.** `t test` of the library does, since step 144
  ([144-examples.md](144-examples.md)).

## Exercises

1. `t doc len` lists many. Which are measures? What does the `#[measure]` in
   what's shown let a caller write?
2. `t doc Discard` says what an impl writes. Which traits can nobody
   write an impl of, and how does `t doc` show it?
3. Rename a function in `core` and leave a comment that names it as it was.
   Which of the tests fail? What would `t doc` need to know to refuse it, and
   which comments that are right would it refuse too?

## Reading

- The rustdoc book, on
  [links by name](https://doc.rust-lang.org/rustdoc/write-documentation/linking-to-items-by-name.html):
  there a link is asked for, with brackets, so one that goes nowhere can be
  a warning.
- Go's `go doc`, which shows a name in the terminal from the source alone.
- Donald Knuth, *Literate Programming* (1984).
