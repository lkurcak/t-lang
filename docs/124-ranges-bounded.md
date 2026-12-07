# Step 124: ranges as bounded iterators

Code: `impl BoundedIterator for Range<usize>` and `impl ExactSizeIterator
for Range<usize>` (`core/ops.t`), with `next` and `next_back` saying when
they give a value; `Checker::keep_law_at` and `Checker::law_instance`
(`src/check/refine/laws.rs`), which prove a law at one type of a generic
impl from what the method says there; `Walk::instance`, the types a
walk reads its parameters at; and `Walk::choose`, a measure's integer `if`
as one variable; and `laws::from_contract`, the laws a call of a method
doesn't learn, as its signature says them.

A range was an iterator that knew how much it had left, `end() - start()`,
but not a `BoundedIterator`, so nothing generic in one could count on it:
`(a..b).enumerate()` said it might panic, as its index might pass the
greatest `usize`, and step 123's guesses skipped a `for` over a range. Now
a range of `usize`s is an `ExactSizeIterator`:

```rust
/// What `a..b` has left after its first value at or past `m`, if one is.
fn after(a: usize, b: { b: usize | a <= b }, m: usize) -> usize with {} {
    for (k, x) in (a..b).enumerate() { // on 0.131: `next` may panic
        if x >= m {
            // `k` is less than the `b - a` values it had.
            return b - a - k - 1;
        }
    }
    0
}

/// How many of `0..n` are even, in a `u8`: at most `n`, which fits.
fn evens(n: { n: usize | n <= 255 }) -> u8 with {} {
    let mut c: u8 = 0;
    for i in 0..n {
        if i % 2 == 0 {
            c += 1; // on 0.131: `+=` may panic
        }
    }
    c
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&after(3, 10, 5))?; // expect: 4
    out.line(&evens(9))?;        // expect: 5
    let n: { n: usize | n == 7 } = (2..9).len();
    out.line(&n)?; // expect: 7
    Ok(())
}
```

## What a range of `usize`s has left

Its `most`, and so its `len`, is what's from its start to its end, or
nothing if it's empty:

```text
impl BoundedIterator for Range<usize> {
    #[measure]
    fn most(&self) -> usize {
        if self.start() < self.end() { self.end() - self.start() } else { 0 }
    }
}

impl ExactSizeIterator for Range<usize> {}
```

It's said by `start()` and `end()`, which `core` exports, not by the
fields, which it doesn't: a measure that reads a field is opaque outside
its module (docs/21-measures.md), and a program's proofs need to see that
`(a..b).len()` is `b - a`. What follows is what every exact
iterator has: `enumerate`'s index is less than the range's length
(docs/117-what-enumerate-counts.md), `count` can't panic, a count kept by
hand in a `for` over one is guessed (docs/123-counts-inferred.md), and
`rev`, `map` and `zip` of one have a `len` too.

`Range<T>` is an iterator of every integer type, but only a range of
`usize`s is bounded. A range of `u64`s, or of `i64`s, can have more values
than a `usize` holds on a 32-bit machine, and of `u128`s on any. A range
of a narrower type, or of `isize`s, would fit, and isn't yet (below, "What
it doesn't do").

## A law at one type of a generic impl

`BoundedIterator`'s law of `next` says each value it gives takes at least
one off `most()`; `ExactSizeIterator`'s, exactly one, and that it gives a
value whenever `len()` isn't 0. Every type implementing them keeps them,
checked where the impls are: for an impl of the law's trait and the impl
of `Iterator` for the same types, `next`'s body is walked again to keep
what the law promises (docs/88-iterator-laws.md).

`Range<usize>`'s impl of `Iterator` is `impl<T: Int> Iterator for
Range<T>`: for more types than the law's trait's impl. The law holds only
at `usize`, where `most` is, so it would need `next`'s body walked at
`T = usize`, and that was refused, as an `impl ExactSizeIterator for
Once<u8>` alone was. Now the law is proved there from what `next` *says*
at `T = usize`, not from its body: a body that only calls `next` at
`Range<usize>`, with what it's given, is walked against the law. That's
how one contract is checked to imply another where a type is used for a
more general one (Liskov and Wing's behavioral subtyping). It needs no
walk of a body at an instance, which would have to read every type in it
there.

So `next` says enough. It said how its start moves, but not that it gives
a value exactly when its start was below its end, which `ExactSizeIterator`'s
law needs; now it does, and `next_back` the same of its end:

```text
fn next(&mut self)
    -> { r: Option<{ v: T | v >= old(self.start()) && v < self.end() }>
         | r.is_some() == (old(self.start()) < self.end()) }
ensures
    self.end() == old(self.end()),
    self.start() >= old(self.start()),
    (self.start() == old(self.start()) + 1 && old(self.start()) < self.end())
        || (self.start() == old(self.start()) && old(self.start()) >= self.end()),
```

A program's own iterator can do the same: here `Iterator` is implemented
for every `Repeat<T>`, `BoundedIterator` only for `Repeat<u8>`, and `next`
says how `left()` moves, so the laws follow:

```rust
#[derive(Discard where T: Discard)]
struct Repeat<T> { left: usize, v: T }

impl<T> Repeat<T> {
    fn new(n: usize, v: T) -> { r: Repeat<T> | r.left() == n } { Repeat { left: n, v } }

    #[measure]
    fn left(&self) -> usize { self.left }
}

impl<T: Copy> Iterator for Repeat<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> { r: Option<T> | r.is_some() == (old(self.left()) > 0) }
    ensures
        self.left() + 1 == old(self.left()) || (self.left() == 0 && old(self.left()) == 0),
    {
        if self.left == 0 {
            return None;
        }
        self.left = self.left - 1;
        Some(self.v)
    }
}

impl BoundedIterator for Repeat<u8> {
    #[measure]
    fn most(&self) -> usize { self.left }
}

impl ExactSizeIterator for Repeat<u8> {}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    let n: { n: usize | n == 4 } = Repeat::new(4, 1u8).len();
    out.line(&n)?;                           // expect: 4
    out.line(&Repeat::new(3, 7u8).count())?; // expect: 3
    Ok(())
}
```

Where `next` says less, the law isn't proved, even though its body keeps
it, and the message says why:

```rust,error
#[derive(Discard where T: Discard)]
struct Repeat<T> { left: usize, v: T }

impl<T: Copy> Iterator for Repeat<T> {
    type Item = T;
    effect e = {};

    fn next(&mut self) -> Option<T> {
        if self.left == 0 {
            return None;
        }
        self.left = self.left - 1;
        Some(self.v)
    }
}

impl BoundedIterator for Repeat<u8> {
    #[measure]
    fn most(&self) -> usize { self.left }
}

fn main() {}
// error: can't prove `!r.is_some() || self.most() < old(self.most())` for the result of `next`
// error: can't prove `self.most() <= old(self.most())` for what `next` ensures
```

The note under each says that `Iterator`'s impl is for every `Repeat<T>`,
so at `Repeat<u8>` the law follows from what `next` says, not its body.

The walk is under the bounds of the law's trait's impl, as a walk of the
body is: here the `Capped` impl's `B: Small` is what makes `n` less than
10, so the law holds of every `X<B, u8>` it's for. Without the bound, it
isn't proved, as an `X<B, u8>` of another `B` can have any `n`:

```rust
trait Small {}

impl Small for u8 {}

trait Pick {
    fn pick(&self) -> usize;
}

trait Capped: Pick {
    law fn pick(&self) -> { n: usize | n < 10 };
}

#[derive(Discard)]
struct X<A, C> { a: A, c: C, n: { n: usize | n < 10 where A: Small } }

impl<A, C> X<A, C> {
    #[measure]
    fn n(&self) -> usize { self.n }
}

impl<A: Discard, C: Discard> Pick for X<A, C> {
    fn pick(&self) -> { n: usize | n == self.n() } { self.n }
}

impl<B: Small + Discard> Capped for X<B, u8> {}

fn get<T: Capped>(t: &T) -> u8 with {} {
    let a = [1u8; 10];
    a[t.pick()]
}

fn main(os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut out = os.stdout;
    out.line(&get(&X { a: 1u8, c: 2u8, n: 3 }))?; // expect: 1
    Ok(())
}
```

## Checking past a range

`most()` is an `if`, and the logic has no `if` of integers: each time a
walk worked out a measure with one, it was a new variable, with two facts,
that it's `end() - start()` where `start() < end()` and 0 where not. Each
is a disjunction, which a proof splits in two. A walk works out `most()`
of the same range many times: for each call's laws, each item invariant
of a `for`, each guess, and twice for a `zip` of two ranges. With two
nested loops over ranges, or a `zip` of two, the proofs past them had
more cases than the solver's limit of 512, or took minutes to find there
were fewer: docs/61's `need(n, y * width + x)` stopped being proved, and a
family of the tests ran for over an hour on one program.

Now each integer `if` of a measure is one variable for each condition and
pair of values (`Walk::choose`), defined by a law, as a quotient is
(docs/72-division.md): worked out again of the same values, it's the same
variable, and what defines it is there once. A closure's summary keeps it,
or makes it again of its own values, as it does a quotient.
`tests/t/range_most_once.t` has both programs, and without the one
variable gives up on the first.

The law is one disjunction of two cases, `c && r == a` or `!c && r ==
b`. Until retrospective 28 it was two, `!c || r == a` and `c || r == b`,
which say the same but split into three cases that can hold, the third
`r == a && r == b`, which adds nothing. A proof that fails looks at every
case until it finds one that can hold, and one past two nested loops over
ranges, the inner enumerated, looked at 488 where it looks at 66: a
function whose effects are inferred, with a product there that could
overflow, took 23 seconds to check where it takes 2.6
(`failed_proofs_past_a_ranges_most` in `tests/proof_work.rs`).

And a call of a range's `next` learns none of the laws (`laws::from_contract`).
Each is a disjunction of what `most()` or `len()` was and is, which a proof
past the call splits, and each was proved from what `next` says at
`usize`, which the call learns too: so a law says nothing the call
doesn't know already. A law of a method whose impl of the law's trait is
for the same types, renamed, is still learned, as it was proved from the
body, and its signature may say less. Two nested loops over ranges in
`tests/proof_work.rs` took 9,132 runs of Fourier–Motzkin with the laws,
and take 2,077 without (about 4,000 on 0.131.0). `t check` of the
program with four parameters more takes 217 ms: 539 with them, and 312
on 0.131.0.

## Why it's sound

- **L7 (a law at one type of a generic impl).** An impl of `S` for `H`
  and the impl of `P` for `G` whose method `m` is the law's, where `H` is
  `G` at `σ`, some types for `G`'s parameters, not all of them distinct
  parameters of `H`'s. The walk proves, generically in `H`'s parameters,
  under the `S` impl's bounds and assuming what `m` asks of its arguments,
  that a call of `m` at `σ` gives and leaves what the law promises. A call
  of `m` at `X = θ(H)`, where the `S` impl's bounds hold, learns the law
  (L1 of docs/88-iterator-laws.md). Monomorphization runs `G`'s impl's `m`
  at `θσ` (coherence: one impl), whose body was walked once, generically,
  to keep what `m` says; that walk is sound at every instantiation its
  bounds hold of, and they hold at `θσ`, as `G`'s impl was found for `H`
  under the `S` impl's bounds. So what `m` says holds when it returns at
  `X`, and with it what the law promises, as the walk proved it follows,
  at every `θ` the bounds hold of.
- **The call learns no law.** It assumes only what `m` says, which was
  proved of its body, apart from any law. Were it to learn the laws of `m`
  at `H`, which it would, as `H` implements `S`, the law would prove
  itself: an `impl BoundedIterator for Once<u8>` whose `next` says nothing,
  and whose `most` is always 1, was accepted that way, and counted wrong
  (`err_soundness_law_specific.t`).
- **The parameters are read at `σ`** (`Walk::instance`), as the call's
  arguments are: the place a parameter names has the type its value has.
  It only adds what's known of their types; without it the walk would know
  less, never more.
- **The interpreter** checks each law at each call of `m` at a type
  implementing `S`, `Range<usize>` too (L6 of docs/88).
- **A measure's `if` is one variable** (`Walk::choose`). Its law says it's
  `a` where `c` holds and `b` where it doesn't, of a variable nothing else
  says anything of yet, so it holds in every state, whatever `c`, `a` and
  `b` are there, as a quotient's does (lemma Q2 of docs/72-division.md). And
  where `c`, `a` and `b` are the same, so is what it is: one variable for
  each says no more than one for each time it's worked out.
- **A call learns no law proved from the method's contract.** Leaving a
  fact out proves less, never more. And it proves no less here, in the
  logic: what the call learns is the method's signature at its types,
  which the walk of L7 proved implies the law, at every instance the law's
  trait's impl is for.

## Tests

`tests/t/range_bounded.t` uses a range's length, its `enumerate`, `count`,
`rev`, `map`, `zip` and `next_back`, and a count kept by hand in a `for`
over one; `err_soundness_range_count.t` refuses a `u8` count of a range
that may be longer than 255, and `err_soundness_range_u8_enumerate.t` says
`enumerate` of a range of `u8`s may still panic. `law_instance.t`,
`law_instance_bounds.t`, `err_law_instance_contract.t` and
`err_soundness_law_instance_bound.t` are the examples above, and
`err_soundness_law_specific.t` the impl that would prove its own law.

`tests/generated/laws.rs`, the family of laws, has impls of the law's
trait for fewer types than `Iterator`'s: of one type, of some with a
parameter of their own, of a type nested in the method's impl's with a
bound, of an array, of a reference, and for a blanket impl's types; each
keeping the law by its body alone, which is refused, by its signature too,
which is accepted, or breaking it, which is refused; called through the
law's trait, through the method's alone, and at the known type, each run
by the interpreter. Two mutations each fail it, and the specific test: a
call that learns its own law, and a law at an instance not checked at
all; a third, the walk without the law's trait's impl's bounds, fails
`law_instance_bounds.t`.

## What it doesn't do

- **Ranges of other types.** A range of `u8`s, `u16`s, `u32`s, their
  signed types', or `isize`s would be bounded on every machine T allows,
  whose `usize` is at least 32 bits, and a `RangeInclusive` of 8 or 16
  bits; each is an impl like `Range<usize>`'s, a signed one's `most`
  needing its width in `usize`s, once a program needs one.
- **A law from a body at an instance.** A method that keeps a law at
  some type, but doesn't say so in its signature, has to say it: its body
  isn't walked again at that type.
- **Another package's generic impl.** The method's impl must be this
  package's, as its walk hangs on that body's check; the law at an
  instance needs only what the method says, so it could be checked in any
  package that sees both impls.
- **A range of literals alone**, `(5..5).count()`, says it can't tell
  their type, as it did before: nothing defaults it to `i64`, and now that
  `len` is of `usize`s alone, `(2..9).len()` takes them to be `usize`s.

## Decisions

- **D1 (owner's): from the contract.** A law at one type of a generic
  impl is proved from what the method says at that type. The alternative
  was walking the method's body there, which proves anything the body
  does, but needs the walk to read every type of the body at that
  instance, wherever it reads one, and a place it missed would mix a
  generic body's facts with an instance's.
- **D2 (Claude's): `usize` only.** What every index loop counts with. The
  other unsigned types that fit can follow, one impl each.
- **D3 (Claude's): exact, not only bounded.** A range knows exactly how
  many it has left, as a slice's iterator does: `len`, and `zip` and `map`
  of one.
- **D4 (Claude's): `most` by `start()` and `end()`.** So a program's proofs
  see what it is (above).

## Exercises

1. `Range<u8>` is bounded on every machine T allows. Write its impl. Why
   does `most` need the `if`, though a `u8` range has at most 255 values?
2. Take `r.is_some() == (old(self.start()) < self.end())` out of `next`.
   Which law can't be proved, and which can still?
3. An impl of `BoundedIterator` for `Range<u64>` couldn't say its `most`
   on every machine T allows. On which, and which law would it break
   there?
4. Why can't the call in the walk of a law at an instance learn the other
   laws of `next` either, `ExactSizeIterator`'s while proving
   `BoundedIterator`'s, say?

## Reading

- Barbara Liskov and Jeannette Wing, *A behavioral notion of subtyping*
  (1994): a subtype's methods keep the supertype's specifications, which
  is checked of their specifications, not their bodies.
- Krishna Kishore Dhara and Gary T. Leavens, *Forcing behavioral
  subtyping through specification inheritance* (1996).
- Rust's `ExactSizeIterator`, implemented for `Range` of `usize`,
  `isize` and the 8- and 16-bit types, and of the 32-bit ones, though on a
  16-bit machine their lengths don't fit, as removing them would break
  programs: a choice to make once.
