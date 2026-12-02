# Step 110: variants as values, and a string's iterators counted

Code: `Checker::variant_values` (`src/check/variants.rs`), which makes a
closure of each variant used as a value, and `Checker::variant_value`
(`src/check/expr.rs`), which makes that closure a function; the
`BoundedIterator` impls of `Lines`, `Chars` and `SplitWhitespace`, and
`decode`'s result, in `core/str.t`.

Advent of Code's first day, solved in T by Codex (t-aoc26's
`FRICTION.md`), found two things that took more writing than they
should. A variant that holds an error was a closure each time an error
became the program's own before a `?`, and a string's lines, numbered,
could panic:

```text
fn solve(input: &str) -> Result<u64, SolveError> with {} {
    for (i, line) in input.lines().enumerate() {
        // error, on 0.117: `next` may panic
        let id = line.parse::<u64>().map_err(SolveError::InvalidId)?;
        // error, on 0.117: `SolveError::InvalidId` has 1 field but 0 were supplied
        ..
    }
}
```

Both are accepted now:

```rust
use core::num::{ParseIntError, saturating_add};

#[derive(Discard)]
enum SolveError { InvalidId(ParseIntError), TooMany }

fn sum(input: &str) -> Result<u64, SolveError> with {} {
    let mut total = 0u64;
    for (i, line) in input.lines().enumerate() {
        if i == 100 {
            return Err(SolveError::TooMany);
        }
        let id = line.parse::<u64>().map_err(SolveError::InvalidId)?;
        total = saturating_add(total, id);
    }
    Ok(total)
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    match sum("12\n30\n") {
        Ok(n) => out.line(&n)?, // expect: 42
        Err(_) => out.line("bad input")?,
    }
    let bad = sum("12\nx\n");
    out.line(&bad.is_err())?; // expect: true
    Ok(())
}
```

## A variant as the function that makes it

A variant with fields, written without them, is the function that makes
it, as a function's name is the function: `SolveError::InvalidId` is a
`fn(ParseIntError) -> SolveError`, `Some` a `fn(T) -> Option<T>` for the
`T` it's given. It goes wherever a function does:

```rust
#[derive(Copy, Debug, Discard)]
enum Op { Add(u8), Mul(u8), Stop }

fn apply(f: fn(u8) -> Op, x: u8) -> Op { f(x) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&f"{Some(2u8).map(Op::Mul):?}")?; // expect: Some(Mul(2))
    out.line(&f"{apply(Op::Add, 3):?}")?;      // expect: Add(3)
    let make = if os.args.len() == 0 { Op::Add } else { Op::Mul };
    out.line(&f"{make(4):?}")?;             // expect: Add(4)
    out.line(&f"{Some(5u8).map(Some):?}")?; // expect: Some(Some(5))
    out.line(&f"{Op::Stop:?}")?;            // expect: Stop
    Ok(())
}
```

Two of them join, as `make` does, since both are functions of the same
type; two closures wouldn't, each a type of its own
(docs/06c-closures.md). A variant without fields is still a value of its
enum, `Op::Stop`.

What it means is the closure a program could write, `|x| Op::Add(x)`,
made a function as a closure that captures nothing can be (lemma K1,
below). So what's said of the closure is said of it: what it's given is
moved into what it makes, what it makes borrows what it's given, and the
types of an enum's type parameters are worked out from what it's called
with.

A variant whose field has a refinement isn't a value, as a function with
a refined parameter isn't one: a call through a value of a function type
wouldn't check the field. The message offers the closure, which is checked
where it's made, with what's known there:

```text
#[derive(Copy, Discard)]
enum Small { It({ v: u8 | v < 3 }), No }

fn main() with {} {
    let _ = Some(2u8).map(Small::It);
    // error: `Small::It` can't be used as a value: its field 0 has a
    // refinement, which a call through a value wouldn't check
    let _ = Some(2u8).map(|x| Small::It(x)); // fine: 2 is below 3
}
```

## A string's iterators, counted

A string's `lines`, `chars` and `split_whitespace` are bounded iterators
now (docs/92-where-a-bound-holds.md): each says how many it has yet to
give at most, its `most`, so `enumerate`'s count of them can't pass the
greatest `usize`, and numbering them can't panic:

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    for (y, line) in "#.\n.#".lines().enumerate() {
        for (x, c) in line.chars().enumerate() {
            if c == '#' {
                out.line(&f"{x} {y}")?; // expect: 0 0
            }                           // expect: 1 1
        }
    }
    for (i, w) in " one  two ".split_whitespace().enumerate() {
        out.line(&f"{i} {w}")?; // expect: 0 one
    }                           // expect: 1 two
    Ok(())
}
```

Each takes at least a byte off what's left for each value it gives, so
what's left is the bound: of `lines` and `split_whitespace`, the bytes of
what they haven't gone through, and of `chars`, the bytes after where it
is, which a refinement of its field says is in the string. That each
keeps the law, giving a value only when its `most` goes down, is proved
of its `next` by the checker, as of any impl (docs/88): `decode`, which
reads a character, says it moves on by at least a byte and stays in the
bytes, and `lines` looks for its `\n` byte by byte rather than through
`find`, whose `Found` says nothing of how far on it is.

## Why it's sound

- **Lemma K1 (a variant as a value is a closure).** `E::V`, where `V`'s
  fields are of types `T1, .., Tn` and `n` is at least one, means `|x1,
  .., xn| E::V(x1, .., xn)` made a `fn(T1, .., Tn) -> E`: what `let f:
  fn(T1, .., Tn) -> E = |x1, .., xn| E::V(x1, .., xn);` makes. It's that
  expression in the program the checker sees, so every rule that holds of
  what a program writes holds of it, and nothing new is checked, compiled
  or run. The closure captures nothing, as a closure made a function must:
  its body names its parameters, and `E` and `V`, which aren't variables.
  Its parameters' names can't be written, so it hides none of the
  program's. Which `E` it is was worked out as for any type's name, before
  the rewrite (`names::names`), so a local enum is the one in scope.
- **Lemma K2 (refined fields).** A function value's calls don't check
  refinements of what they're given (docs/78), so a variant whose field is
  refined can't be one. The closure would be refused anyway, as its body
  can't prove the field's refinement of a parameter it knows nothing of;
  refusing first only says why.
- **Lemma S1 (counted).** A `BoundedIterator`'s law is proved of each
  impl's `next` (docs/88, docs/92), so `Lines`, `Chars` and
  `SplitWhitespace` keep it by the same proof as every other impl, from
  `decode`'s result and `split_at`'s, each proved of its own body. What
  `enumerate` counts is then below the greatest `usize`, by
  `Enumerate`'s invariant (docs/93).
- **The interpreter checks.** `t run --interp` checks each refinement it
  can, of every value, and the laws are checked where they're relied on.

The tests are `tests/t/variant_values.t`, `err_variant_value_*.t` and
`str_iterators_bounded.t`; `err_soundness_enumerate_split.t`, which was of
`chars` until now, keeps `enumerate` of an unbounded iterator a `panic`.

## What it doesn't do

- **`Self::V`** isn't a variant in an impl of its enum, called or not:
  write the enum's name.
- **`split`** isn't bounded yet: it gives one piece more than it finds
  separators, and two more of an empty one, so its bound is what's left
  plus two, which could pass the greatest `usize` for all the checker
  knows of a string's length. Rust's rule, that no value is bigger than
  the greatest `isize`, would bound it.
- **Ranges** aren't bounded iterators yet (docs/92).
- **A closure that only makes a variant**, `|e| E::V(e)`, could be said
  to be `E::V`; there's no lint for it.

## Decisions

- **D1 (owner's): a function type**, as a function's name is, so two
  variants join, rather than a closure of a type of its own each time.
- **D2 (Claude's): refused where a field is refined**, rather than
  checked at each call through the value: a function value's calls check
  nothing of what they're given, and the closure is there to write.
- **D3 (Claude's): rewritten once names are known**, by the checker,
  rather than where paths are resolved (`modules.rs`), which doesn't know
  a function's local types.

## Exercises

1. `let f = Some; let g = Some;` and then `f(1u8)` and `g(true)`: why is
   that fine, and why is `let f = Some; f(1u8); f(true);` not?
2. Write `enum Tok<'a> { Word(&'a str) }` and take `s.split_whitespace()
   .map(Tok::Word)` into a `List<Tok>`. What does the list borrow, and
   for how long?
3. `chars`'s `most` is the bytes after where it is. Why isn't it an
   `ExactSizeIterator`, and what would its `len` have to be?
4. Write `split`'s `most`, with its `done` and `empty` fields, and find
   the string for which it overflows.

## Reading

- Barendregt, *The Lambda Calculus* (1984), on η-conversion: a
  constructor and its η-expansion are the same function.
- The Rust Reference, *Enumerations*: a tuple-like variant's name is also
  a function, with a type of its own that coerces to a function pointer.
