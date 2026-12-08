# Step 123: counts the checker guesses

Code: `src/check/refine/guesses.rs`, the invariants guessed for a `for`'s
loop (`Walk::guesses_at`, `assume_guesses`, `check_guesses`);
`Checker::walk_mir_as` (`src/check/refine/mir.rs`), which walks a body
again with them; `Walk::counted` (`src/check/refine/diagnostics.rs`),
what a message says of a count; `BoundedIterator`'s law of `filter`
(`core/iter.t`); and, for the interpreter, `Checker::keep_guesses`
(`src/check/refine.rs`) and `Body::guessed` (`src/mir.rs`), which write
the guesses kept into the body, and `Interp::guessed` (`src/interp.rs`),
which checks them.

Advent of Code's third day, in t-aoc26, counted a grid's rows by hand,
and couldn't prove the count didn't overflow. Step 117 explained why, and
what invariant to write (docs/117-what-enumerate-counts.md, "A count kept
by hand"). Now none is needed:

```rust
fn count_lines(s: &str) -> usize with {} {
    let mut height: usize = 0;
    for _line in s.lines() {
        height += 1; // on 0.130: `+=` may panic
    }
    height
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&count_lines("a\nb\n"))?; // expect: 2
    Ok(())
}
```

`height` goes up by one with each line `lines` gives, and each line takes
at least one off what `lines` has left at most, `most()`, which started at
the string's length. So `height + it.most()` never grows, and `height` is
never more than the length, which a `usize` holds. That's the invariant
step 117's note said to write. The checker now guesses it.

## What it guesses

For each `for` over a `BoundedIterator`, and each variable of an integer
type the loop gives a new value (one it doesn't declare), the checker
guesses that the variable moves by at most one with each value the
iterator gives, up or down. With `v₀` and `m₀` what `v` and `it.most()`
were as the loop started, those are two invariants:

```text
v + it.most() <= v₀ + m₀    // up: a count
v - it.most() >= v₀ - m₀    // down: one counting down
```

A count of a list's values is at most its length, after the loop too. A
`u8` count of an array of 255 fits. A variable kept as an index, `i`,
indexes another slice as long: in the body, `next` has taken at least one
off `it.most()`, so `i` is less than the length. And one counting down from
the length is never below what's left:

```rust
use alloc::list::List;

fn repetitions(history: &List<u64>, g: u64) -> { n: usize | n <= history.len() } with {} {
    let mut count: usize = 0;
    for old in history.iter() {
        if *old == g {
            count = count + 1;
        }
    }
    count
}

fn small(a: &[u8; 255]) -> u8 with {} {
    let mut n: u8 = 0;
    for x in a {
        if *x > 1 {
            n += 1;
        }
    }
    n
}

fn same(a: &[u64], b: { b: &[u64] | b.len() == a.len() }) -> { n: usize | n <= a.len() } with {} {
    let mut i: usize = 0;
    let mut n: usize = 0;
    for x in a {
        if *x == b[i] {
            n = n + 1;
        }
        i = i + 1;
    }
    n
}

fn left(s: &[u8]) -> usize with {} {
    let mut left = s.len();
    for _x in s {
        left -= 1;
    }
    left
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut h: List<u64> = List::new();
    h.push(3);
    h.push(4);
    h.push(3);
    out.line(&repetitions(&h, 3))?;           // expect: 2
    out.line(&small(&[2; 255]))?;             // expect: 255
    out.line(&same(&[1, 2, 3], &[1, 0, 3]))?; // expect: 2
    out.line(&left(&[1, 2, 3]))?;             // expect: 0
    Ok(())
}
```

Each path through the body may add one: a `continue` after adding one, an
`if` that adds one on each branch, a value skipped with `it.next()`. A
variable set back to 0, or to anything no more than it was, keeps the
first guess. A count in an inner loop that starts from 0 each time round
the outer one is bounded by the inner iterator; and `filter` now says it
starts with what its iterator had, as `map`, `enumerate` and `rev` did, so
what it gives can be counted too.

## Which guesses it keeps

A guess is assumed at the loop's head and must hold wherever the loop goes
round again, at the end of its body and at each `continue`, as a written
invariant must (docs/54-loop-invariants.md). One that doesn't is dropped,
and the body walked again without it. A guess that held only because
another did, which didn't, is dropped in the next walk:

```rust,error
fn last(a: &[u8]) -> u8 with {} {
    let mut i: usize = 0;
    let mut j: usize = 0;
    let mut s: u8 = 0;
    for _x in a {
        j = i;
        if i < 1000 {
            i = i + 2;
        }
        s = a[j];
    }
    s
}

fn main() {}
// error: can't prove `i < self.len()` for argument `i` of `index`
```

In the first walk with guesses, `j`'s holds, from `i`'s: `j` is what `i`
was at the head. `i`'s doesn't, as it goes up by two. In the second, `j`
is what `i` was, which nothing bounds, and `j`'s falls too. Of three
values, `j` is 0, 2, and then 4, past the end. This is Houdini's way:
start from every candidate, drop those that don't hold, until all left
do. What's left is the greatest set of them that's an invariant together.

A count that goes up by two, or past what its type holds, is refused, and
the note at the `for` says which. Here `n` may go up by two, and the note
points at the `}` where it may have:

```rust,error
fn twice(a: &[u8; 100]) -> u8 with {} {
    let mut n: u8 = 0;
    for x in a {
        n += 1;
        if *x > 0 {
            n += 1;
        }
    }
    n
}

fn main() {}
// error: `+=` may panic, but `twice` doesn't say `with panic`
```

```text
note: `n` counts up in this `for`, but may go up by more than one with each
value the iterator gives, so what the iterator has left doesn't bound it:
an `invariant` on the loop can say what does
note: here `n` may have gone up by more than one since the loop's head
```

And a guess that holds may not be enough: a `u32` count of a string's
lines is at most the string's length, which a `u32` may not hold.

```text
note: `h` goes up by at most one with each value of this `for`, so it's at
most what it was as the loop started plus what the iterator had at most
then, which isn't known to keep it in `u32`
```

## When it walks again

Guessing costs a walk of the body for each round, so the checker guesses
only where it may help: where the first walk, which guesses nothing, left
a proof undone, a failed refinement or an operator that may panic, whose
explanation names a variable such a loop gives a new value. Then it
guesses everything it can of every such loop in the body, so what's
proved doesn't depend on which proof asked.

It takes four walks with guesses at most. Past them, or where the walk
it'd keep is worse anywhere than the first (a proof the logic gave up on
with more facts), the first walk's is what's known, as if nothing had
been guessed. In T's programs, a body that guesses keeps its first or
second walk with guesses.

## What the interpreter checks

A guess that's kept is an invariant, and the interpreter, `t run
--interp`, checks it as it checks one that's written
(docs/54-loop-invariants.md): at the loop's head, each time round. If it
ever doesn't hold, the checker was wrong, and it says so.

The walk that's kept says where each guess it assumed is: in which body,
of which loop, of which variable and which iterator. The body that's kept
for running then has two statements for it, which compiled code leaves
out, as it does a written invariant's. Where the loop is entered, `starts`
keeps what the guess is of, `v + it.most()`, as it is then: that's `v₀ +
m₀`. At the head, `guessed` works it out again, and it must be no more;
or of a count down, `v - it.most()`, no less. `t mono` prints them, here
of `small`'s `n` above, `_2`, and its iterator, `_6`:

```text
    bb1: {
        _6 = move _5;
        starts _2 - _6.most();
        starts _2 + _6.most();
        goto bb3;
    }
    ...
    bb3: {
        guessed _2 - _6.most() >= what it started as;
        guessed _2 + _6.most() <= what it started as;
        ...
```

`most` is the measure of the iterator's type in each copy, as a
predicate's call of it is (docs/86-trait-contracts.md), so code generic in
its iterator is checked at each iterator it's given.

Before 0.132.2 the interpreter saw only what follows from a guess: an
operator proved not to overflow that does, an index proved in range that
isn't. So a guess kept wrongly could pass. A count taken to go up by one
that goes up by two, over an array of 100, ends at 200, which a `u8`
holds, and nothing the checker proved of it fails. Now it's stopped the
second time at the head, where the count is 2 with 99 values left: 101,
which started as 100.

Only the guesses of the walk whose proofs are kept are written into the
body: the walk under the function's own signature, which assumes what
every call has. A walk under a bound (docs/92-where-a-bound-holds.md), or
against a law's signature (docs/88-iterator-laws.md), assumes more than
that, and what it guessed isn't checked.

## Why it's sound

- **Lemma G1 (a guess kept is an invariant).** The walk that's kept
  assumed, at each loop's head, its written invariant and the guesses of
  it the walk didn't refute, and proved each of them at every edge back to
  the head: so it's the walk of the same body with those guesses written
  as invariants, checked by docs/54's rule (lemma I1). The first part,
  that it holds as the loop starts, holds by how it's made: `v₀ + m₀` is
  the sum of what `v` and `it.most()` are there, so `v + it.most() <= v₀ +
  m₀` holds of them with equality. `v₀ + m₀` is a sum of variables of the
  logic, of values the loop doesn't change: a place the loop changes is
  forgotten at the head, and has a new variable, which the guess is of;
  the old one is what it was. A path where a guess isn't proved refutes
  it, and that walk isn't kept.
- **Lemma G2 (one walk's, whole).** What's kept is one walk's: which
  operators it proved, the effects it ruled out at each site, the proofs
  that failed, the const's value. Never some of one and some of another.
  So nothing proved under a guess another walk refuted is kept. Each walk
  starts from the body afresh, and what one walk leaves in the checker
  (what `field_asks` asks, a measure's bound to check) is of the body, not
  of what was assumed, and the same in each.
- **Lemma G3 (the first is always sound).** The first walk guesses
  nothing, and is the walk there was before. Keeping it, past the walks
  with guesses or where they'd do worse, is keeping what was proved
  without them.
- **Lemma G4 (`filter`'s law).** `Iterator::filter`'s body makes a
  `Filter` of its iterator, whose `most` is that iterator's: the law is
  proved of every impl of `BoundedIterator` where core is checked, as
  `map`'s is (docs/88-iterator-laws.md).
- **The message only reads.** `Walk::counted` reads which guesses were
  refuted, where, and which are assumed, and adds no fact.
- **Lemma G5 (the interpreter reads what's there).** A guess's variable
  is an integer, which nothing moves out of. Where it has no value yet as
  the loop starts, a `let mut n;` first given one in the loop, nothing is
  kept, and nothing checked until the loop next starts. Its iterator has
  its value where the loop is entered, as the `for` has just made it, and
  at the head, where `next` borrows it each time round, which the borrow
  checker saw. The two statements are added once the borrow checker and
  drop elaboration are done with the body, and nothing compiled reads
  them: the C is the same.

The tests are `tests/t/counts_inferred.t`, of the third day's count, t-
chess's, an index, counts down, a `u8` of 255, each path that adds one,
counts reset, an inner loop's, `filter`, `enumerate`, `chars`,
`split_whitespace`, code generic in its iterator, and a closure's body,
each refused on 0.130.0; and `err_soundness_counts_*.t`: a count that may
go up by two, or by two at a `continue`, two loops of 200 that count to
400 in a `u8`, a count in an inner loop the outer doesn't start again, one
counting down from one less than the length, the iterator started again,
a guess that holds only from one that doesn't, and a chain of five such,
past the walks it takes. `tests/generated/counts_inferred.rs` counts with
seventeen bodies over fifteen iterators of 255 and 256 values, up from 0 and
down from 255: each accepted only where it holds and fits, the
interpreter's oracle checking those run; one accepted wrongly would
overflow when it runs, as every value counts. Five mutations each fail one
of these: no guess ever refuted, a walk kept with refuted guesses, the last
walk kept past the cap, `v₀` left out of what a guess is of, and a guess
not proved at a `continue`.

The interpreter's check has two tests of its own, in `guesses.rs`. Each
takes a program the checker passes by its guesses and changes its MIR so
that the count moves by two, as if the checker had kept a guess that
doesn't hold: the interpreter stops it at the head, and with the check
taken out it runs to its end, 200 in a `u8`. They count up and down, in a
closure that borrows the count and one that has a copy of it, and in an
inner loop that starts from more the second time. The generated family
asks that each program it accepts has its guesses in what `t mono`
prints. Ten mutations of the check each fail a test: no guess written
into the body, none ever failing, nothing kept as the loop starts, or
kept again each time round, or from the first time only, the comparison
the other way, a count down read as one up, the check put where the loop
is entered, `most` left the trait's in a copy, and no place for a
variable a closure captured.

## What it doesn't do

- **A count across loops**: in an inner loop the outer one doesn't start
  again from 0, a count is bounded by nothing the checker guesses. A sum
  of every inner iterator's `most()` is what would bound it.
- **Measures of what the loop changes**: a list that a `for` pushes one
  value to with each value isn't known to be as long as the iterator was,
  `out.len() + it.most() == m₀`. That's a guess of another shape, of a
  measure where these are of a variable.
- **Fields and what's lent**: `self.n += 1`, and a variable changed
  through a `&mut` a call or a closure is given, are guessed nothing of as
  a count. (Since step 130 each is guessed to only go up, and to only go
  down: docs/130-one-way.md.)
- **Other loops**: a `while`, a `while let` and a `loop` get no count
  guesses, nor, until step 124, a `for` over a range, which wasn't a
  `BoundedIterator`: one of `usize`s is now (docs/124-ranges-bounded.md),
  and one of another type still isn't. (Since step 130 they get one-way
  guesses.)
- **`skip`** says nothing of what it starts with, so a count of what it
  gives isn't bounded.
- **More than one a value**: `n += 2` with each value is bounded by twice
  what the iterator had, a guess of another shape.

## Decisions

- **D1 (owner's): up and down.** Each variable is guessed to move by at
  most one with each value, either way: a count, an index kept by hand,
  and a countdown, one rule. Rejected: up only, which is what the backlog
  said, and leaves a countdown needing an invariant; and an equality with
  `len()` of an exact iterator too, so `i == s.len()` is known after the
  loop, which nothing in T's programs needs yet.
- **D2 (Claude's): only where a proof was left undone.** A body every
  proof of which passes isn't walked again, so a program that checked
  checks in the same time. Guessing always, in one walk, would add a proof
  for each guess at each edge back to a head of every `for` that changes
  a variable, most of which nothing needs.
- **D3 (Claude's): every guess, once guessing.** The guesses of the
  whole body, not only those of the variable a failed proof named: what's
  proved is then Houdini's result, the greatest set of them that holds
  together, and doesn't depend on which proof asked.
- **D4 (Claude's): a cap, cut to the first walk.** Each walk drops at
  least one guess, so there are at most as many walks as guesses; four is
  more than any of T's programs takes, and past it nothing guessed is
  kept, as every cap in the checker cuts to what isn't known.
- **D5 (Claude's): `filter`'s law.** Without it, a count of what `filter`
  gives isn't bounded by what it was given, though it's the same
  argument as `map`'s.

- **D6 (Claude's, 0.132.2): the interpreter checks what's kept.** Each
  guess of the walk that's kept is two statements of the body, as a
  written invariant is one, so every run under the interpreter checks it,
  and `t mono` shows it. Rejected: a table beside the bodies, which
  monomorphisation would have to copy for each copy; and checking where
  the count changes rather than at the head, which isn't where the
  invariant is said to hold.

## Exercises

1. Why is the guess checked at each `continue`, and not only at the end
   of the body? Write a body whose count adds two only on a path to a
   `continue`.
2. `j = i` in the example above held in the first walk with guesses, and
   fell in the second. Write a body where three walks with guesses are
   needed, and one where five are.
3. A count reset to 0 keeps the guess `v + it.most() <= v₀ + m₀`. Which
   fact makes `0 + it.most() <= v₀ + m₀` hold, where `v₀` is 0?
4. Write the invariant that bounds a count that goes up by two with each
   value, and say why the checker wouldn't guess it.
5. `t mono` a function that counts in a `for`, and find where its `starts`
   and `guessed` are. Why is `starts` at the end of the block before the
   head, and not in the head?

## Reading

- Flanagan and Leino, *Houdini, an Annotation Assistant for ESC/Java*
  (2001): the candidates, refuted and dropped until what's left holds.
- Flanagan and Qadeer, *Predicate Abstraction for Software Verification*
  (2002): invariants as the strongest conjunction of given predicates
  that's inductive, as Houdini finds.
- Garg, Löding, Madhusudan and Neider, *ICE: A Robust Framework for
  Learning Invariants* (2014): candidates learned from examples rather
  than given, for when a fixed set of shapes isn't enough.
