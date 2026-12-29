# Step 143: slice patterns

Code: `Parser::one_rest` and `named_rest` (`src/parser.rs`), which read a
`..` among a pattern's values, and its name; `ast::slice_parts`, the one
place that says which of a slice's values a pattern is for;
`Checker::pattern` and `unreached` (`src/check/patterns.rs`);
`lengths` and `reached` (`src/exhaust.rs`); `Proj::Front`, `Back` and
`Rest` and `Pat::Slice` (`src/mir.rs`); `apart` (`src/borrowck/loans.rs`);
and `borrow_rest` and `slice_as_long` (`src/check/refine/mir.rs`).

What's done with the words of a command depends on how many there are and
what the first says. Until now a pattern couldn't say that of a slice, so
t-grep, which prints no file names when it's given one path, matched a
pair, `(paths.len(), paths.first())`, with an arm for a length of one and
no first value, which can't be. Now it's a pattern:

```rust
fn command(args: &[&str]) -> &'static str {
    match args {
        [] => "what to do?",
        ["play", name] if name.len() > 3 => "play one",
        ["play", ..] => "play",
        [_, .., "--quiet"] => "quietly",
        _ => "more",
    }
}

fn sum(xs: &[u32]) -> u64 with panic ends by xs.len() {
    match xs {
        [] => 0,
        [x, rest @ ..] => *x as u64 + sum(rest),
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(command(&["play", "maze"]))?;            // expect: play one
    out.line(command(&["draw", "maze", "--quiet"]))?; // expect: quietly
    out.line(&sum(&[1, 2, 3]))                        // expect: 6
}
```

## What they match

`[a, b]` matches a slice of exactly two values, where `a` matches the
first and `b` the second. With a `..` among them, it matches a slice of at
least as many as the others name: `[a, .., z]` has a pattern for the first
and one for the last, of a slice of two or more, and `[..]` is every
slice. There's one `..` at most, as with two nobody could say which values
are whose.

`rest @ ..` names what `..` stands for. It's a slice of the same values,
one after another in the same memory, so it costs a pointer and a length,
and nothing is copied. It may be empty.

A slice is always behind a reference, so a pattern gets to one through it,
and what it binds is borrowed, as it is of any value behind a reference:
`x` above is a `&u32` and `rest` a `&[u32]`, and of a `&mut [u32]` each is
a `&mut`. `&[a, .., b]` has the `&` written, and copies `a` and `b` out,
so they must be `Copy`; there `..` can't have a name, as what's left would
be a slice with nothing in front of it.

A `List` isn't a slice, but it lends one, and so do an array whose length
is a const parameter and a `str`. The error says which method does:

```rust,error
use alloc::list::List;

fn first(xs: &List<u8>) -> u8 {
    if let [a, ..] = xs { *a } else { 0 }
}
// error: this pattern is for an array or a slice of at least 1, but the value is `List<u8>`; `as_slice()` lends one: `xs.as_slice()`
```

## Which slices are covered

A `match` has to have an arm for every value, and there's no end to the
slices. But an arm looks at a few of a slice's first values and a few of
its last, so past some length they're all alike to it:

> **Lemma E1.** Let `L` be longer than each pattern of an exact length,
> and at least as long as the most first values one names and the most
> last values one names, together. Then two slices of `L` or more with
> the same first values and the same last values, as many as those, are
> matched by the same patterns.

Neither is matched by a pattern of an exact length, as both are longer
than it. One with a `..` asks that a slice is as long as its first and
last together, which both are, and then looks only at those. So `lengths`
has a constructor for each length below `L`, and one for all the rest,
whose fields are `L` values, the first ones first and the last ones last,
which don't overlap. From there it's the algorithm for enums
(docs/02-adts.md). What isn't covered is said as a pattern:

```rust,error
fn f(xs: &[bool]) -> u8 {
    match xs {
        [] => 0,
        [true, ..] => 1,
        [.., true] => 2,
        [_, _, ..] => 3,
    }
}
// error: non-exhaustive `match`: `[false]` not covered
```

## What an arm knows

In an arm, the slice's length is known, and how what's left compares:

```rust
fn middle(xs: &[u8]) -> u8 with {} {
    match xs {
        [] => 0,
        [_] | [_, _] => xs[0],
        _ => xs[xs.len() / 2],
    }
}

fn index_in(xs: &[u8], i: usize) -> u8 with {} {
    match xs {
        [_, rest @ .., _] if i < rest.len() => xs[i + 1],
        _ => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&middle(&[1, 2, 3]))?;       // expect: 2
    out.line(&index_in(&[1, 2, 3, 4], 1)) // expect: 3
}
```

> **Lemma R1.** Where `[p1, .., pf]` matches `s`, `s.len()` is `f`. Where
> a pattern of `f` first and `b` last values and a `..` does, it's `f + b`
> or more, and what's left is a slice `rest` with `rest.len() + f + b ==
> s.len()`, whose values are `s`'s, so what `s`'s type says of its values
> holds of `rest`'s.

That's what the pattern's test compares as it runs, and how `rest` is
made. Where a pattern *doesn't* match, less is known. If its values'
patterns match anything, only the length can have failed, so the arms
after know it isn't that: in `middle`, the last arm has three values or
more. If one of them looks at a value, as `[1, ..]` does, the slice may be
as long and start with 2, so nothing is learned: the logic says nothing of
a slice's values one by one.

The length is the reference's, not the memory's, and a new value of the
variable has its own. A `match`'s guards can't put another slice there
before the arm binds what it names (lemma G2 of docs/129-guards.md): what
the pattern was found through is lent to the `match` until then.

As `rest` is shorter where something is named beside it, a function that
goes on with it `ends by xs.len()`, as `sum` does above.

What's left keeps what the slice's type says when it's written to, too:

```rust,error
type Digit = { d: u8 | d < 10 };

fn set(xs: &mut [Digit]) {
    if let [_, rest @ ..] = xs && let [x, ..] = rest {
        *x = 10;
    }
}
// error: can't prove `d < 10` for what's written through `*x`
```

## Written to at once

A pattern of a `&mut [T]` may bind several of its values, each a `&mut`:

```rust
fn reverse<T>(xs: &mut [T]) with {} ends by xs.len() {
    if let [first, rest @ .., last] = xs {
        core::mem::swap(first, last);
        reverse(rest);
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut xs = [1u8, 2, 3, 4, 5];
    reverse(xs.as_mut_slice());
    out.line(&f"{xs:?}") // expect: [5, 4, 3, 2, 1]
}
```

That's sound as no two of them are the same value. In the MIR, which is
what the borrow checker reads, value `i` from the first is a place
`Front(i)`, `i` from the last is `Back(i, n)`, where `n` is the least
number of values the pattern matches, and what's left is `Rest(f, b)`:

> **Lemma B1.** Of one slice: two `Front`s, or two `Back`s, are apart if
> their numbers differ. `Front(i)` and `Back(j, n)` are apart if `i + j +
> 1 < n`. `Front(i)` and `Rest(f, b)` are apart if `i < f`, and `Back(j,
> n)` and `Rest(f, b)` if `j < b`.

`Back(j, n)` is only a place where the slice has `n` values or more, `len`
of them, and it's the one at `len - 1 - j`, which is at least `n - 1 - j`,
so after `i`. What's left is from `f` up to `len - b`. Any other two are
taken to overlap. Within one pattern they're all apart, as each value has
one pattern. `swap` above is given two values of one slice, for which
`split_at_mut` and two checked indexes were needed before.

## The `else` of an `if let`

`if let p = e { .. } else { .. }` is a `match` whose second arm is made
from `p`: it takes apart what `p` misses, so that what's thrown away there
is thrown away on purpose (docs/28-if-let.md). It's made before types are
known. `[a, b]` matches every array of two, but not every slice, so for
`Some([a, b])` the `else` has to have `Some([..])` beside `None`. Of an
`Option<[Fd; 2]>`, whose values can't be thrown away, that alternative
would be refused for what it does with arrays that never get there.

> **Lemma E2.** An alternative of the `else` that no value gets to, as
> the pattern and the alternatives before it match all it does, can be
> left out: every value is matched by the same arm as before, and binds
> the same.

The check for unreachable patterns finds them, once the types are known
(`exhaust::reached`), and the MIR is built without them. So what 0.150.0
took of arrays is taken still.

## Checked against a model

`tests/generated/slice_patterns.rs` has a model of all this in Rust, and
random `match`es, with alternatives, guards and names, on slices of
`bool`s, integers, options, tuples and slices. What each gives, interpreted
and compiled, is what the model says. A `match` is accepted without a `_`
exactly where the model finds no slice that no arm takes, and what the
error says isn't covered isn't. Reading one past the shortest slice that
gets to an arm is always refused; reading the last of it is accepted where
the patterns go by length alone. And what's written through the parts of a
`&mut [u8]` lands where the model has them. Beside the seeds the tests
have, 36,000 others were run once, with nothing found.

## What it doesn't do

- **Name what's left of an array.** `let [first, rest @ ..] = a;` of an
  array would bind an array of `N - 1` values, a length worked out from
  another, which T has no way to write (docs/22-arrays.md). Match on
  `a.as_slice()`, whose `..` is a slice.
- **`x @ Some(_)`**, a name for a value that a pattern takes apart. `@` is
  read only before a slice's `..`. The error says what to write instead.
- **Take two patterns' values at once.** `if let [a, ..] = s && let [..,
  z] = s` is refused for a `&mut`, as the second asks for the length while
  `a` is lent, though it's sound. Write one pattern, `[a, .., z]`.
- **Know a slice's values.** `[1, ..]` tells an arm nothing of `xs[0]`.

## Decisions

- **D1: `rest @ ..`, as Rust has it.** `..rest` is shorter, but `..`
  followed by something is a range in a pattern already, `..9`, and whoever
  knows Rust types the other.
- **D2: `@` for nothing else, yet.** No program of T's has asked for `x @
  Some(_)`. A name for the whole and names for its parts are two ways to
  the same value, which matters where one is a `&mut` or can't be copied.
- **D3: an array isn't a slice here.** `[a, .., z]` of an array copies or
  moves its values out, as it did.
- **D4: a list has to say `as_slice()`.** Nothing says what type a `match`
  wants of what it's given, so a `&l` isn't used as a slice there as it is in
  a call (docs/146-lending-with-ref.md), and the error has the words to add.

## Exercises

1. `[a, .., b]` and `[a, b, ..]` both match a slice of two. Which places
   has the MIR for `b` in each, and when are they the same value?
2. In `lengths`, leave out the `+ 1` of an exact length. Which `match`
   that isn't exhaustive is then accepted?
3. Write `fn is_sorted(xs: &[u8]) -> bool` with `[a, b, ..]`. What does it
   take to go on with all but the first, and how does it `ends by`?
4. `middle`'s last arm knows of three values. Turn `[_] | [_, _]` into
   `[0] | [_, _]`. What does the error say is known, and why isn't `[0]`
   part of it?
5. Why does `Back` carry `n`? Find two patterns of which `apart` couldn't
   say, without it, whether the first of one is the last of the other.

## Reading

- The Rust reference, *Slice patterns* and *Rest patterns*, and RFC 2359,
  which has why `..` stands alone and takes its name with `@`.
- Maranget, *Warnings for pattern matching* (2007), and the comments of
  rustc's `rustc_pattern_analysis::constructor` on slices, which cut
  lengths as `lengths` does.
