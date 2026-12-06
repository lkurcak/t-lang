# Step 126: strings in the libraries

Code: `str::split_once` (`core/str.t`); `str::replace` and `join`, of a
slice, an array or a list (`alloc/string.t`, `alloc/list.t`);
`Checker::added_method` and where `lookup_method` asks for it
(`src/check/traits/methods.rs`), `ImplDef::library` (`src/traits.rs`),
and `Checker::unused_dependencies` (`src/check.rs`).

Advent of Code's fifth day split `"12->5"` around its `->` with `find`,
`split_at` and `strip_prefix`, and replaced `"12"` in `"1212"` by reading
it from the left with `strip_prefix` into a new `String`: `str` had no
`split_once` and no `replace`. t-fmt wrote its own `join` of a
`List<String>`. Now:

```rust
use alloc::list::List;
use alloc::string::String;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    if let Some((a, b)) = "12->5".split_once("->") {
        out.line(&f"{a} and {b}")?; // expect: 12 and 5
    }
    out.line(&"1212".replace("12", "5"))?; // expect: 55
    out.line(&["a", "b"].join(", "))?;     // expect: a, b
    out.line(&[1u8, 2, 3].join(" "))?;     // expect: 1 2 3
    let mut names: List<String> = List::new();
    names.push(String::from("x"));
    names.push(String::from("y"));
    out.line(&names.join("+"))?; // expect: x+y
    Ok(())
}
```

- **`s.split_once(pat)`** is what comes before where `pat` is first
  found and what comes after it, or `None` if it isn't found. It takes a
  `Pattern`, a `char` or a `&str`, as `split` and `find` do, and the two
  pieces together are no longer than `s`: `{ s: (&str, &str) | s.0.len()
  + s.1.len() <= self.len() }`. It's core's, as it gives pieces of `s`.
- **`s.replace(from, to)`** is a new `String` of `s`'s characters with
  `to` wherever `from` is found, front to back, no two places
  overlapping: `"aaa".replace("aa", "b")` is `"ba"`. It's `split(from)`'s
  pieces with `to` between them, so an empty `from` is found before and
  after each character, as `split` finds it: `"ab".replace("", "-")` is
  `"-a-b-"`, as in Rust.
- **`x.join(sep)`**, of a slice, an array or a `List` of what's
  `Display`, is each value written as `f"{x}"` writes it, with `sep`
  between each two. Of strings it's Rust's `join`; of numbers or
  characters it writes them, so `[1u8, 2, 3].join(" ")` needs no `map`
  to strings first.

`replace` and `join` give a `String`, which is alloc's: so they're
alloc's too, though `str` and slices are core's.

## Methods a library adds

A struct's or enum's methods are in its module, where its private fields
are (docs/06d-modules.md). A type built into the language, `str`, a
slice, an array, `char` or a float, has its methods in core; a library
built into T can give it more, as alloc gives `str` its `replace`. A
program can't, as before: its trait is what it implements for one.

A library's are found as core's are, by `x.m(..)`, with two differences:

- **They come last.** A call looks for a method among the type's own,
  core's, then among the traits in scope, and only if neither has one of
  the name among what other libraries add. A program's trait with a
  `join` for `[u8; 2]` is what `[3u8, 4].join(",")` calls, alloc listed
  or not.
- **They're found where the library is listed.** A package with a
  `t.toml` names only the libraries it lists, and a method one adds is
  part of what it names: calling it where it isn't listed is the error a
  path into it is, and its fix lists it.

```text
error: `str` has a method `replace` from the `alloc` library, which
       this package's `t.toml` doesn't list in its `libraries`
 --> main.t:3:22
  |
3 |     out.line(&"1212".replace("12", "5"))?;
  |                      ^^^^^^^
  = help: list `alloc` in `libraries`
```

A program of one file has every library, so for it there's nothing to
list. And calling one counts as naming the library: a package that lists
alloc only to call `replace` isn't told it doesn't need it.

A library can't add a method a type already has, core's or another
library's: alloc's `impl str` with a `len` is refused where it's written.
So which method a name means never hangs on the order impls are looked
at in.

## Why it's sound

What a method call means is decided by name, before any type rule; this
step adds no rule the type system leans on, only which names resolve,
and the methods it adds are safe T over core's, checked as any code is.
What it keeps are the facts about packages docs/35-libraries.md proves:

- **R1 (listing a library changes nothing that checked; L2 of
  docs/35).** A library's methods of a type are looked at only where
  neither the type's own methods nor any trait in scope has one of the
  name. A call that resolved without them resolves to the same method
  with them, and listing alloc only turns calls that were errors into
  calls that resolve. No two libraries give a type the same name, so a
  call that finds one finds the same one whatever else is listed.
- **R2 (what a program reaches is in what it lists; L3).** A call of a
  method a library adds resolves only in a package that lists the
  library, so the code it runs is in a listed library, as a path's is.
  Values a dependency gives were reachable before, by their own types'
  methods, and still are.
- **R3 (local; L1).** Whether a call resolves, and to what, depends on
  the package's own `t.toml` and what's in scope where it's written,
  never on what a dependency lists.

The tests are `tests/t/strings_in_the_libraries.t`, every method on
characters of one byte and of more, empty patterns and separators, and
nothing found; `err_lib_unlisted_method` (R2); `lib_method_after_trait`, a
program's trait whose `join` an array has, and alloc's at another length
(R1); and `lib_method_names_library`, a package that lists alloc only to
call `replace`, with no warning.

## What it doesn't do

- **No `collect`.** `it.collect::<List<String>>()` needs a trait `C:
  FromIterator<Item = Self::Item>`, and an equality bound between two
  projections is refused ("an equality bound can only say a projection
  is a type without projections in it"); it's the next item on the
  backlog, with t-libs' `B: Layer<Num = A::Num>`, the same bound. Today
  a list is filled by a `for` and `push`.
- **No `rsplit_once`, `replacen`, `splitn`, `repeat`, `concat` or case
  changes,** each a method a program can write with `split` and `find`
  until one needs it.
- **No `join` of an iterator.** `join` is of a slice, an array or a list;
  an iterator's values are joined once they're collected, which waits
  for `collect`.

## Decisions

- **D1 (the owner's): alloc adds methods to `str` and slices,** found
  where alloc is listed and after the traits in scope, rather than a
  trait to import (`use alloc::string::Text;`, one more import for every
  user) or functions on `String` (`String::replace(s, ..)`, which reads
  less naturally and leaves `s.replace` "no method"). Rust's shape, with
  the lookup rule that keeps L2.
- **D2 (the owner's): `join` of anything `Display`,** rather than of
  strings alone through a new trait (Rust's `Borrow<str>`, which T can't
  write without trait parameters). Strings are `Display`, as writing one
  is its characters, and numbers and characters join with no `map`.
- **D3 (Claude's): `collect` is a step of its own.** It needs equality
  bounds between projections, a change to the trait system that t-libs'
  `nn` wants too; done here it would have been most of the step.
- **D4 (Claude's): a library's methods come after the traits in scope,**
  not before as a type's own do. Before would let listing alloc change
  which method `[3u8, 4].join(",")` calls; after, listing it only adds
  methods where there were none. C#'s extension methods and Kotlin's
  extension functions come after a type's own members for the same
  reason.
- **D5 (Claude's): arrays and lists join too,** as their own methods,
  `self.as_slice().join(sep)`, as each already gives `iter` and `get`:
  T doesn't make an array or a list a slice to find a method.

## Exercises

1. `"aaa".replace("aa", "b")` is `"ba"`, not `"bb"`. Write `replace` with
   `find` and `split_at` instead of `split`, and say which of your
   variables makes the places found not overlap.
2. Why must a program's trait with a `replace` be in scope to win over
   alloc's, but needn't be for a type's own method to win over it? What
   would go wrong if alloc's came before traits in scope?
3. A library `text` lists alloc and exports `fn shout(s: &str) -> String`
   that calls `s.replace(..)`. A program depends on `text` and lists
   nothing. Can it call `text::shout`? Can it call `replace`? Why is
   that the same as for a `String` that `text` gives it?
4. `split_once` says `s.0.len() + s.1.len() <= self.len()`. When is it
   equal? Write the refinement that says how much less, and the pattern's
   type that would have to say how long what it finds is.

## Reading

- The Rust standard library's `str::replace`, `str::split_once` and
  `[T]::join`, whose meanings these follow, `join`'s `Borrow<str>` bound
  aside.
- The C# language specification, *Extension methods*: methods a static
  class adds to a type, found only where its namespace is imported, and
  only when the type has no applicable method of its own.
- Kotlin's documentation, *Extensions*: "if a class has a member
  function, and an extension function is defined which has the same
  receiver type, the same name, and is applicable to given arguments,
  the member always wins."
