# Step 118: inclusive ranges

Code: `Parser::range_from` (`src/parser.rs`), which reads `a..=b`; the
rewrite of a range in `src/check/modules.rs`, which makes it
`core::ops::RangeInclusive::new(a, b)`; `RangeInclusive`, its `next` and
its `next_back` (`core/ops.t`); and `Checker::pending_refinements`
(`src/check/refine.rs`), which puts a function's type parameters in scope
for its signature's predicates.

Advent of Code's third day, in t-aoc26, wanted `for _i in 0..=2`. `t
check` refused it and suggested `0..(2 + 1)`. With an end that's worked
out, `0..n + 1`, that needs `n + 1` proved to fit, which it needn't be;
and a loop to the greatest value of a type can't be written that way at
all, as `0..256u8` doesn't fit in a `u8`:

```rust
fn sum(a: &[u64], n: usize) -> u64 with panic {
    let mut s = 0;
    if n < a.len() {
        for i in 0..=n { // on 0.125: `a..=b` isn't supported (yet)
            s = s + a[i];
        }
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&sum(&[1, 2, 3, 4], 2))?; // expect: 6
    let mut n: u32 = 0;
    for _ in 0..=255u8 {
        n = n + 1;
    }
    out.line(&n)?; // expect: 256
    Ok(())
}
```

## From `a` to `b`, both included

`a..=b` is written and binds as `a..b` is: less tightly than any
operator, so `0..=n - 1` is `0..=(n - 1)`, and it doesn't chain. It means
`core::ops::RangeInclusive::new(a, b)`, as `a..b` means `Range::new(a,
b)`, named by its symbol so that a program's own `RangeInclusive` can't
change it (lemma C4 of docs/06e-core.md). It's empty if `a` is after `b`,
and a range written with two constants that is gets the `empty_ranges`
warning, as `5..0` does.

It's an iterator of any integer type, from either end, and what it gives
is at least `a` and at most `b`. A `for` knows it, through adapters too
(docs/82-item-invariants.md):

```rust
fn need(_x: { x: u8 | x >= 3 && x <= 9 }) {}

fn spread(a: u32, b: u32) -> u32 with {} {
    let mut m = 0;
    for x in a..=b {
        m = x - a + (b - x);
    }
    m
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    for x in 3u8..=9 {
        need(x);
    }
    out.line(&spread(4, 9))?; // expect: 5
    let b: [u8; 3] = [10, 20, 30];
    for (x, y) in (0..=2).zip((0..=2).rev()).skip(2) {
        out.line(&f"{b[x]} {b[y]}")?; // expect: 30 10
    }
    Ok(())
}
```

`x < b` isn't known, as it isn't so of the last value
(`err_soundness_range_inclusive_end.t`), nor is `x + 1` known to fit where
`b` is the greatest of its type (`err_soundness_range_inclusive_greatest.t`).

## What it has left

A range is two numbers, `start` and `end`, and what it has left is always
`start..=end`: it's empty exactly when `start` is after `end`. `next`
gives its start and takes it up by one. That can't be done of the
greatest value of a type, `255` of a `u8`, which has nothing after it.
But then the start is the end too, as nothing is after it, and `next`
takes the end down instead: having given 255, `250u8..=255` is
`255..=254`, empty. `next_back` does the same from the other end, taking
the start up at the least value. So it needs no flag to say it's done, as
Rust's has (`exhausted`), and its two measures say all there is of it:

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut it = 254u8..=255;
    let (a, b, c) = (it.next(), it.next(), it.next());
    out.line(&f"{a:?} {b:?} {c:?}")?; // expect: Some(254) Some(255) None
    out.line(&f"{it:?}")?;            // expect: RangeInclusive { start: 255, end: 254 }
    let mut it = 3u8..=5;
    let (p, q, r) = (it.next(), it.next_back(), it.next());
    out.line(&f"{p:?} {q:?} {r:?} {it.next():?}")?; // expect: Some(3) Some(5) Some(4) None
    Ok(())
}
```

Its signatures say what step 82's item invariant reads: what `next` and
`next_back` give is at least the start and at most the end they had, the
start never comes down and the end never goes up:

```text
fn next(&mut self) -> Option<{ v: T | v >= old(self.start()) && v <= old(self.end()) }>
ensures
    self.start() >= old(self.start()),
    self.end() <= old(self.end()),
    ..
```

## A count kept by hand

`Range`'s `next` says by how much it moves its start: by one when it
gives a value, and not at all when it doesn't (docs/84-counting.md). An
inclusive range's moves its start or, at the greatest value, its end, so
what it says is that the two come one closer each time it gives a value,
and that nothing moves when it doesn't, which is when it's empty:

```text
(self.start() + old(self.end()) == old(self.start()) + self.end() + 1
    && old(self.start()) <= old(self.end()))
    || (self.start() == old(self.start())
        && self.end() == old(self.end())
        && self.start() > self.end()),
```

`next_back` says the same. So a count and what's left, `it.end() -
it.start() + 1`, together never grow, as a slice iterator's count and its
`it.len()` don't:

```rust
fn ones(a: &[u8; 64]) -> { m: u8 | m <= 64 } with {} {
    let mut m: u8 = 0;
    for s in it: 0..=63u8 invariant m + it.end() <= it.start() + 63 && it.start() <= it.end() + 1 {
        if a[s as usize] == 1 {
            m = m + 1;
        }
    }
    m
}

fn all() -> { m: u16 | m <= 256 } with {} {
    let mut m: u16 = 0;
    for _ in it: 0..=255u8 invariant m + it.end() <= it.start() + 255
        && it.start() <= it.end() + 1
    {
        m = m + 1;
    }
    m
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut a = [0u8; 64];
    a[3] = 1;
    a[60] = 1;
    out.line(&ones(&a))?; // expect: 2
    out.line(&all())?;    // expect: 256
    Ok(())
}
```

`it.start() <= it.end() + 1` says what's left is never less than none:
that's what bounds the count after the loop, as a range that was empty
from the start, `9..=3`, has an end below its start by more than one.

## `greatest::<T>()` in a signature

A first `next` said which end it takes in: its start, but where that's
the greatest value of `T`, its end (D3 says why it doesn't). A predicate
could say `greatest::<T>()` of a type parameter in a loop's invariant,
but not in a signature, which said "unknown type `T`": a signature's
predicates are checked once every impl is collected, after the
function's own scope is gone, and nothing put its type parameters back.
They're there now, as in its body:

```rust
use core::num::greatest;

fn room<T: Int>(x: T) -> { r: bool | r == (x < greatest::<T>()) } { x < greatest::<T>() }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let x = 254u8;
    if room(x) {
        out.line(&(x + 1))?; // expect: 255
    }
    Ok(())
}
```

A call learns it of the type it's called at, `greatest::<u8>()` there, as
it learned `T` itself. The types a signature's predicates name weren't
resolved either: `greatest::<Byte>()` of an alias, `type Byte = u8`, said
"unknown type `Byte`" in a signature, and renaming a type
parameter missed them. Both look inside the predicates now.

## Why it's sound

- **R1 (sugar).** `a..=b` is the call `RangeInclusive::new(a, b)`, made
  where paths are resolved and named by its symbol, as `a..b` is; nothing
  after that knows a range was written, so nothing else is trusted.
- **R2 (`RangeInclusive` says what it does).** Its fields are private, and
  only `new`, `next` and `next_back` write them; each signature is proved
  of its body when core is checked, as any. Neither can overflow: `next`
  adds one only to what's below the greatest value of `T`, and takes one
  only from the greatest, which is above the least, as every integer type
  has more than one value (the logic knows the greatest of any `T: Int`
  is at least 127, an `i8`'s, and its least at most 0); `next_back` the
  same the other way.
- **R3 (what a loop knows is lemma I2 of docs/82).** The start only goes
  up and the end only comes down, under both methods of the protocol, and
  each gives a value within the two it had. So every value it ever gives
  is within the two it started with.
- **G1 (`greatest::<T>()` in a signature).** It's the predicate a loop's
  invariant could already say, now resolved where the signature's type
  parameters are in scope. What it stands for at a call is decided as
  every type in the signature is: by the call's type arguments, which
  replace `T` before the logic asks for its bounds (`Walk::term`); in the
  function's own body `T` is opaque, with bounds the logic knows only as
  any integer type's. Where a call's type arguments don't name the
  parameter, as when an impl of a trait's method calls its own `U`, the
  predicate can't be represented: the impl proves it of nothing and is
  refused, and its caller assumes nothing of it
  (`err_soundness_greatest_in_signature_renamed.t`). `Self` there is
  still refused, as it was.

The tests are `tests/t/range_inclusive.t`, to the greatest `u8`,
`usize` and from the least `isize`, from both ends, through adapters,
and the counts; `greatest_in_signature.t`; `err_soundness_range_inclusive_*.t`,
the last value isn't below the end, the first of a reversed range isn't
an index of as many, and one past the greatest doesn't fit;
`err_soundness_greatest_in_signature_*.t`, a signature that lies and one
whose impl renames the parameter; and `tests/generated/inclusive.rs`, of
every integer type but `isize` and `usize`, ranges of none to four values
at each edge of the type and around zero, gone through by `next`, by
`next_back`, by both in turn and by `for` loops, forward and reversed,
each call compared with what Rust's `a..=b` gives, compiled and
interpreted, and each loop checking `x - a` and `b - x`.

## What it doesn't do

- **Slices by `a..=b`.** `s.slice(a..b)` takes a `Range`; an inclusive one
  would be a second method, or a trait both ranges have, which Rust's
  `RangeBounds` is. Once a program needs it.
- **Open ranges**, `a..`, `..b` and `..=b`, which patterns have, aren't
  expressions.
- **A count by `enumerate`.** Neither range is a `BoundedIterator`, so
  `(a..=b).enumerate()` says it may panic, as `(a..b).enumerate()` does
  (the backlog's "ranges as bounded iterators"). An inclusive range of all
  of `usize` has more values than a `usize` can count. (Since step 124, a
  `Range` of `usize`s is one, and an inclusive range still isn't:
  docs/124-ranges-bounded.md.)

## Decisions

- **D1 (Claude's): Rust's syntax and name.** `a..=b` is what patterns
  already wrote, and what the parser's message pointed to; the type is
  Rust's `RangeInclusive`, beside `Range`.
- **D2 (Claude's): no flag.** Rust's `RangeInclusive` has a third field,
  `exhausted`, set when it gives its last value, so its start and end
  stay what they were. Here the end comes down instead, at the one value
  where the start can't go up: what's left is always `start..=end`, two
  measures say everything of it, and two equal ranges have the same
  values left. Its start and end after it's done are what that rule
  leaves, as Rust's documentation leaves them unspecified.
- **D3 (Claude's): one equation for how far it moves, not which end.**
  `next` could say which end moves, its start but at the greatest value
  its end, so that `m <= it.start()` would count a range that stops below
  the greatest, as it does `0..64`. That's a third case in a disjunction
  the walk splits on at every call: 400 loops over inclusive ranges took
  770 ms to check, against 610 for as many over `a..b`; with the
  equation, 680. A count by what's left is written the same way from
  either end, for every range.
- **D4 (Claude's): what it gives is `Some` or `None` isn't tied to
  whether it was empty,** as `Range`'s `next` doesn't say it either. It
  would tell a `while let` that the range is empty after it, but cost as
  much again at every call (860 ms there).
- **D5 (Claude's): `greatest::<T>()` in signatures is fixed here,** as
  the first `next` needed it, though the last doesn't. It was on the
  backlog as a message to improve.

## Exercises

1. Why can't `next` take the start up past the greatest value of its
   type and leave the end where it is? What would `start..=end` say of
   what's left if it could?
2. `0..=0u8` is given by `next_back`. Which of its two numbers moves,
   and why can't it be the other?
3. `ones` counts with `m + it.end() <= it.start() + 63`. Why isn't `m <=
   it.start()`, as for `0..64`, enough here? Which call of `next` would
   break it, and in which range?
4. Rust's `RangeInclusive` keeps a flag. Write two of its ranges that
   have the same values left but aren't equal. Can that happen here?

## Reading

- Rust's `core::ops::RangeInclusive`, whose `exhausted` flag and the
  discussion of its cost (rust-lang/rust#45222) led to its present shape.
- Dijkstra, *Why numbering should start at zero* (EWD 831, 1982): why
  half-open ranges are the usual ones, and what an inclusive one costs at
  the edge of a type.
- Swift's `ClosedRange`, `a...b`, beside its `Range`, `a..<b`: two types,
  as here.
