# Step 128: a range by a step

Code: `Range::step_by`, `StepBy` and its impls of `Iterator` and, of
`usize`s, `BoundedIterator` (`core/ops.t`); and in the logic, a second
try of a case with the bounds of the names a factor's equal to
(`lemmas` and `equal_classes`, `src/check/refine/logic.rs`).

Advent of Code's fourth day, in t-aoc26, looks at every `period`th byte
from each start. A loop by a stride was a `while`, and in a function that
can't panic, its addition had to be guarded by hand, as `index + period`
can pass the end of the slice, and for big enough values the greatest
`usize`:

```text
let mut index = start;
while index < bytes.len() {
    ...
    if period >= bytes.len() - index { break; }
    index = index + period;
}
```

`bench/float/matmul.t`'s tiles were three such loops. Now a range has
`step_by`, and a `for` over it knows what it does over the range:

```rust
/// Whether every `period`th byte from each start agrees, where it's known.
fn agrees(bytes: &[u8], period: { p: usize | p > 0 }) -> bool with {} {
    for start in 0..period {
        let mut color = b'?';
        for i in (start..bytes.len()).step_by(period) {
            let now = bytes[i]; // `i < bytes.len()`
            if now != b'?' {
                if color != b'?' && color != now {
                    return false;
                }
                color = now;
            }
        }
    }
    true
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&agrees(b"ab?ab", 2))?;   // expect: false
    out.line(&agrees(b"ab?ab?a", 3))?; // expect: true
    Ok(())
}
```

## From the start, a step apart

`(a..b).step_by(s)` gives `a`, then `a + s`, `a + 2 * s` and so on, each
below `b`, as Python's `range(a, b, s)` and Rust's `(a..b).step_by(s)`
do. It's a `core::ops::StepBy<T>`, of any integer type, and its step is
of that type too. Each value is one addition, however big the step: it
doesn't call the range's `next` `s` times.

Where adding the step would pass the greatest value of its type, it goes
to the end instead, so it can't panic, and gives no more:

```rust
fn values<T: Int + core::fmt::Display>(it: core::ops::StepBy<T>) -> alloc::string::String
with alloc
{ it.collect::<alloc::list::List<T>>().join(" ") }

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    out.line(&values((0usize..10).step_by(4)))?;                      // expect: 0 4 8
    out.line(&values((3u32..10).step_by(100)))?;                      // expect: 3
    out.line(&values((250u8..255).step_by(3)))?;                      // expect: 250 253
    out.line(&values((core::num::least::<i8>()..127).step_by(100)))?; // expect: -128 -28 72
    Ok(())
}
```

A step of 0 would give the start forever, so the step is `{ s: T | s >
0 }`, and a call that can't prove it is refused where it's written. A
literal proves it, and so does a const, or a value of `1..n`:

```rust,error
fn every(s: &[u8], k: usize) -> u8 {
    let mut m = 0;
    for i in (0..s.len()).step_by(k) {
        m = s[i];
    }
    m
}

fn main() {}
// error: can't prove `s > 0` for argument `step` of `step_by`
```

A caller that knows nothing of its step says so, `k: { k: usize | k >
0 }`, or checks, `if k > 0`.

## What a loop knows

What it gives is at least where it started, and below its end, which it
keeps, and its start never goes back: `next` says so as a range's does,
so `for x in (a..b).step_by(s)` knows `a <= x` and `x < b`, through
adapters too (docs/82-item-invariants.md). It isn't told that `x` is a
whole number of steps from `a`: that's `(x - a) % s == 0`, a remainder by
an unknown, which the logic doesn't have (docs/72-division.md).

A stride over `usize`s is a `BoundedIterator`, as a range of them is:
its `most` is what's from its start to its end. That's more than it has
left, by a factor of its step, but each value it gives takes at least one
off, so `enumerate`'s index can't overflow, nor can `count`, and a count
kept by hand in a `for` over one is guessed, bounded by what's from `a`
to `b` (docs/123-counts-inferred.md):

```rust
/// How many of `0..n` it gives by threes, counted in a `u8`: at most `n`,
/// which fits.
fn thirds(n: { n: usize | n <= 255 }) -> u8 with {} {
    let mut c: u8 = 0;
    for _i in (0..n).step_by(3) {
        c += 1;
    }
    c
}

/// Each value's index is less than what's from `a` to `b`.
fn indexed(a: usize, b: { b: usize | a <= b }) -> usize with {} {
    let mut left = 0;
    for (k, _x) in (a..b).step_by(7).enumerate() {
        left = b - a - k;
    }
    left
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&thirds(10))?;                      // expect: 4
    out.line(&indexed(3, 40))?;                  // expect: 32
    out.line(&(0usize..11).step_by(5).count())?; // expect: 3
    Ok(())
}
```

It's an upper bound, not exact: `(0..600).step_by(2)` has 300 values,
too many for a `u8`, and a count of `(0..500).step_by(2)`'s 250 in one is
refused as well, as the checker bounds it by 500. What it has left
exactly is what's from its start to its end divided by its step, rounded
up, which a measure can't say, as it divides only by constants.

## Tiles

`bench/float/matmul.t` multiplies matrices in tiles of 64 by 64, each a
range by a step, whose end is the next tile's start or the matrix's end:

```rust
use alloc::list::List;

const TILE: usize = 4;

fn min(a: usize, b: usize) -> { m: usize | m <= a && m <= b } with {} {
    if a < b { a } else { b }
}

/// Puts `v` in row `i`, column `j` of `m`, `n` by `n`, row by row.
fn set(
    n: usize,
    m: { m: &mut [u64] | m.len() == n * n },
    i: { i: usize | i < n },
    j: { j: usize | j < n },
    v: u64,
) with {} {
    m[i * n + j] = v;
}

/// Numbers each element of `m`, `n` by `n`, by the column its tile starts
/// at, a tile at a time.
fn tiled(n: usize, m: { m: &mut [u64] | m.len() == n * n }) with {} {
    for ii in (0..n).step_by(TILE) {
        let ie = min(ii + TILE, n);
        for jj in (0..n).step_by(TILE) {
            let je = min(jj + TILE, n);
            for i in ii..ie {
                for j in jj..je {
                    set(n, m, i, j, jj as u64);
                }
            }
        }
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut m = List::filled(5 * 5, 0u64);
    tiled(5, m.as_mut_slice());
    out.line(&m.as_slice().slice(5..10).join(" "))?; // expect: 0 0 0 0 4
    Ok(())
}
```

`ii + TILE` can't overflow: `ii` is below `n`, and `n * n` is the length
of a slice, so `n` is far from the greatest `usize`. (In four nested
loops, `m[i * n + j]` is past what the proof procedure's integers reach, a
limit of its own, so `set` takes the indices with what's known of them, as
docs/105-float-speed.md's `at` does.)

## What a `for` knows of a product

That `ii + TILE` fits wasn't proved of a `for`, though it was of the
`while` it replaces: the same was true of `for ii in 0..n`. What the logic
knows of a product, `n * n`, comes from lemmas about its factors
(docs/51-products.md): from `n >= ii + 1`, that `n * n >= ii * n + n`,
and so on. After `while ii < n`, or `if ii < n`, that's a fact of `n`. In
a `for`, it isn't: what the loop knows is that `ii` is below the
iterator's `end()`, and that `end()` is what it was, which is what the
range was made with, `n`. Each is an equation of two names, and a lemma
found its bounds only in facts that name the factor itself. Following
them took three products, `n * end`, `end * ii`, and so on, where the
lemmas stop at two.

Now a case the lemmas don't refute is tried again with each factor's
bounds and those of every name its equations make equal to it, as classes
(`equal_classes`, a union–find, which `congruences` already used): `ii <
end()` and `end() == n` make `n >= ii + 1` a bound of `n`, and the
`while`'s proof goes through. A bound in terms of the class, as `n ==
end()` is, is left out, as it says nothing the class doesn't; and of the
class's names, those made last, the nearest loop's, come first, as the
lemmas a case gets are limited to 64. Three nested strides, as the
benchmark's, are proved so (`products_through_ranges.t`).

It's a second try, not the first: each lemma more is constraints more,
which change the order Fourier–Motzkin eliminates variables in, and with
it which numbers get too big for it. With these bounds in the first try,
two nested loops indexing `y * width + x`, which were proved, weren't
(`products_in_scope.t`, `range_most_once.t`). A case refuted before is
refuted as it was.

## Why it's sound

A stride is core's code, checked as any; what changed in the checker is
the second try of a case (P1, P2).

- **S1 (`StepBy` says what it does).** Its fields are private, and only
  `step_by` and `next` write them; each signature is proved of its body
  when core is checked. `next` can't overflow: it adds the step by
  `checked_add`, and where that has no value, goes to the end. Its result
  is `Some` exactly when its start was below its end, and then its start
  goes up: by the step, which its field's refinement says is more than 0,
  or to the end, which was above it.
- **S2 (its step is never 0).** The field is `{ s: T | s > 0 }`, which
  `step_by` proves of its argument where it makes one, and which `next`
  assumes and keeps, as it doesn't write it. Nothing else can make one,
  its fields being `core`'s (`err_soundness_step_by_forge.t`).
- **S3 (what a loop knows is lemma I2 of docs/82).** Its start only goes
  up, its end stays, and each value it gives is at least its start and
  below its end. So every value it ever gives is within the range it was
  made of.
- **S4 (bounded at `usize`, lemma L7 of docs/124-ranges-bounded.md).**
  Its `Iterator` impl is for every `StepBy<T>`, its `BoundedIterator` impl
  for `StepBy<usize>`, so the laws are proved from what `next` says at
  `usize`, not from its body: that it gives a value only where its start
  was below its end, and that its start then goes up, takes at least one
  off `end() - start()`. The interpreter checks the laws at each call of
  `next` at `usize` (L6 of docs/88-iterator-laws.md).
- **P1 (the bounds of a class are its names' bounds).** Two names are in
  a class only by a chain of the case's own equations of two names, `x ==
  y`, or `x - y <= 0` with `y - x <= 0`: one of the two inequalities
  alone joins nothing (`err_soundness_product_bound_one_side.t`). So in
  every assignment of integers that satisfies the case, the names of a
  class have one value, and a bound the case states of one, `w <= L`, is
  a bound of each, `u <= L`. A lemma made of it, `u * v <= L * v` where
  the case proves `v >= 0`, holds in every such assignment, as each lemma
  of docs/51 does: a theorem of the integers whose premises are the
  case's. Adding it refutes no case that has a solution.
- **P2 (the second try ends, and proves no less).** It's made once for a
  case, only where the first lemmas didn't refute it, with the same limits:
  64 lemmas, two levels of products, three splits of a sign, and the cases
  and constraints of a proof. The first try is what it was, so whatever
  was proved is proved the same way, and an error of the first (too many
  cases) is still the end of the proof. Which names come first is by their
  numbers, as the walk makes them, so the answer depends on nothing but
  the question.

## Tests

`tests/t/step_by.t` has the examples above, its values near the least
and the greatest of `i8`, `u8`, `i64` and `usize`, empty strides, steps
past the end, and what `start()`, `end()` and `step()` say. The refusals:
`err_step_by_zero.t` and `err_step_by_unknown_step.t`, a step of 0 or one
that may be; `err_soundness_step_by_past_end.t`, `s[i + 1]` of a value
below the end; `err_soundness_step_by_count.t`, a count in a `u8` of a
stride whose range may be longer than 255; and
`err_soundness_step_by_forge.t`, a `StepBy` made by hand.

`tests/generated/step_by.rs`, the family, has strides of every integer
type but `isize`: ranges of none to ten values at each edge of the type
and around zero, by steps of 1, 2, 3, 9 and the greatest value of the
type, each call of `next` compared with counting from the start by the
step while below the end, compiled and interpreted; each `for` checks
`x - a` and `b - x`, proved, and of `usize`s a count kept in a `u8`,
`enumerate` and `count`, in functions that can't panic. A `next` that
steps twice, which keeps the contract, fails it, and so does one that
doesn't say its values are below the end.

`products_through_ranges.t` has `ii + 64` in a `for` over `0..n` and the
benchmark's three nested strides, each proved to fit from `n * n` being
a length; `err_soundness_product_bound_one_side.t` refuses it where the
range's end is only at least `n`. Each of these mutations of the second
try fails the golden tests: no second try (`products_through_ranges.t`);
one inequality joining a class (`err_soundness_product_bound_one_side.t`);
the bounds in terms of the class kept, and the class's names oldest first
(`products_through_ranges.t`, whose three strides those leave unproved).

## What it doesn't do

- **An exact length.** `(a..b).step_by(s).len()` would be what's from `a`
  to `b` divided by `s`, rounded up: a measure dividing by an unknown, or
  a count kept in the stride beside its start, with an invariant that
  multiplies two unknowns.
- **Inclusive ranges.** `(a..=b).step_by(s)` is a stride of its own, as
  its end may be the greatest value of its type.
- **Back to front.** `rev()` of a stride starts at its last value, `a +
  s * ((b - a - 1) / s)`, which `next_back` would work out.
- **A step of another type.** Rust's step is a `usize` whatever the
  range's type; here it's the range's, as no integer type converts to
  another in code generic in it.
- **Every iterator's `step_by`.** Rust has it for any iterator, skipping
  values with `nth`, which ranges override to jump. Here it's a range's
  own; an iterator's would need `nth`, its laws, and what its values are
  (docs/83-sources.md).
- **Strides of other types, bounded.** Of `u8`s, `u16`s, `u32`s and the
  signed types, as for ranges (docs/124-ranges-bounded.md).
- **One try with every bound.** The class's bounds are a second try, as
  in the first they changed which constraints overflowed in two proofs
  that held. A solver whose numbers can't overflow (big integers, or
  Pugh's Omega test, docs/72-division.md) could take them at once.

## Decisions

- **D1 (owner's): a range's own.** `(a..b).step_by(s)` adds `s` each
  time, rather than Rust's `Iterator::step_by`, which on a range calls
  its `next` `s` times a value unless ranges can jump, with `nth`: a step
  of its own, with laws, for what no program has asked.
- **D2 (owner's): a step of 0 is refused where it's written.** The step's
  type says it's more than 0, as `cut`'s says its index is in the slice.
  Rust panics; a precondition costs nothing as it runs, and a caller that
  doesn't know its step checks it once, where it knows what to do.
- **D3 (Claude's): the step is of the range's type.** What adding needs,
  in code generic in the type. A range of `usize`s, the one bounded, steps
  by a `usize`, as Rust's does.
- **D4 (Claude's): bounded, not exact, and only of `usize`s,** as a range
  of `usize`s is the one bounded; its `most` is by its start and end
  alone, which a measure can say.
- **D5 (Claude's): `StepBy<T>`, in `core::ops`.** Named after its method,
  as core's adapters are (`Map`, `Skip`, `Rev`), and beside `Range`, as
  it's a range's.
- **D6 (Claude's): the product lemmas follow equations, in this step.**
  The benchmark's tiles, written with `step_by`, end at `min(ii + TILE,
  n)`, as its Rust and C do, which the `while` loops proved and a `for`
  didn't. Ending a tile another way, `if n - ii > TILE { ii + TILE } else
  { n }`, is proved without it, but made the tiled multiply 5% slower,
  as clang optimizes the loop nest differently; with `min`, strides take
  the time the `while`s did.

## Exercises

1. Why does `next` add by `checked_add` rather than compare `self.end -
   n` with the step? For which types could that difference overflow?
2. `next` goes to its end where adding would pass it, rather than to `n
   + step`. Is a stride that goes past its end, then gives `None`, any
   less right? What would `most` have to say then?
3. Take `self.start() > old(self.start())` out of what `next` ensures,
   leaving `>=`. Which law can't be proved, and what would `(0..5).
   step_by(1).enumerate()` say?
4. Write `most` exactly for a stride whose step is always 2. Which
   division does it use, and why can a measure say that one?

## Reading

- Python's `range(start, stop, step)`, a sequence of its own, whose step
  may not be 0 (it raises `ValueError`).
- Swift's `stride(from:to:by:)`, a `StrideTo` beside its ranges rather
  than a method of them.
- Rust's `Iterator::step_by`, which panics on a step of 0, and its
  specialization for ranges, which steps by adding.
- Dijkstra, *Why numbering should start at zero* (EWD 831, 1982): the
  half-open range a stride is made of.
