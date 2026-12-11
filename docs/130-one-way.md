# Step 130: what a loop keeps of what it lends

Code: `src/check/refine/guesses.rs`, the one-way guesses of a loop's
values (`Walk::terms_before`, `one_way_at`, `check_guesses`), and what
the first walk tries of them (`ahead_head`, `ahead_edge`, `ahead`);
`Checker::walk_mir_as` (`src/check/refine/mir.rs`), which walks a body
again with them; `logic::bounds_taken` (`src/check/refine/logic.rs`),
which bounds a failed proof may take, and `logic::plan`, which lemmas of
products the logic makes past 64; `Walk::proof_failure`
(`src/check/refine/diagnostics.rs`), which asks for them, and
`Walk::operator_proof`, which doesn't try again what the walk before
failed; and, for the interpreter, `GuessOf` (`src/mir.rs`) and
`Interp::guess_sum` (`src/interp.rs`).

Advent of Code's eighth day, in t-aoc26, copied letters from a list back
onto its end. What it copied was known to be in the list before the loop,
`last < values.len()`, but `push` lends the list `&mut`, so the loop's
head forgot its length, and `values[last]` couldn't be proved. Now it is:

```rust
use alloc::list::List;

fn append(values: &mut List<char>, last: usize) with alloc {
    if last >= values.len() {
        return;
    }
    for _ in 0u8..2 {
        let letter = values[last]; // on 0.137: can't prove `i < self.len()`
        values.push(letter);
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut values: List<char> = List::new();
    values.push('a');
    values.push('b');
    append(&mut values, 1);
    out.line(&values.len())?; // expect: 4
    Ok(())
}
```

`values.len()` was more than `last` as the loop started, and `push` only
makes it longer: so it's more than `last` each time round. That's an
invariant, `values.len() >= n₀`, of what the length was then. The checker
now guesses it.

## What it guesses

At the head of each loop, `for`, `while` or `loop`, the checker forgets
what it knew of each place the loop changes, a variable it assigns or a
place it lends `&mut` (docs/54-loop-invariants.md). Before it does, it
notes each integer it knew there: a variable, a field, and a measure of
what's at such a place, `values.len()` or a slice reference's `len()`.
Each, `t`, with `t₀` what it was as the loop started, is guessed to only
go up, and to only go down:

```text
t >= t₀    // up
t <= t₀    // down
```

Each is assumed at the head, as a written invariant is, and must hold
wherever the loop goes round again; those that don't are dropped, and the
body walked again without them, as step 123's counts are
(docs/123-counts-inferred.md, "Which guesses it keeps"). What's left is
the greatest set of them that holds together.

So a power of two from 1 is never 0, which t-life wrote as `invariant r
>= 1`; an index counted down from a length is in range, which t-libs'
`rand` wrote as `invariant i <= s.len()`; and a field, through a
reference, that only grows stays above what it was:

```rust
fn halve(n: u32, k: u32) -> u32 with {} {
    let mut r: u32 = 1;
    let mut i: u32 = 0;
    while i < k {
        if r < 1000 {
            r = r * 2;
        }
        i = i + 1;
    }
    n / r
}

fn largest(s: &[u8]) -> u8 with {} {
    let mut i = s.len();
    let mut best: u8 = 0;
    while i > 0 {
        i -= 1;
        if s[i] > best {
            best = s[i];
        }
    }
    best
}

#[derive(Discard)]
struct Tally { n: u64 }

fn per(t: &mut Tally, k: u32) -> u64 with {} {
    if t.n == 0 {
        return 0;
    }
    let mut i: u32 = 0;
    while i < k {
        if t.n < 1000 {
            t.n = t.n + 1;
        }
        i = i + 1;
    }
    1000 / t.n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&halve(100, 3))?;       // expect: 12
    out.line(&largest(&[3, 9, 2]))?; // expect: 9
    let mut t = Tally { n: 5 };
    out.line(&per(&mut t, 5))?; // expect: 100
    Ok(())
}
```

A value that goes down on some path, at a `continue` too, or that's
lent to a call that says nothing of it, keeps neither guess:

```rust,error
fn clear(n: &mut u64) with {} {
    *n = 0;
}

fn per(n: &mut u64, k: u32) -> u64 with {} {
    if *n == 0 {
        return 0;
    }
    let mut i: u32 = 0;
    let mut q: u64 = 0;
    while i < k {
        q = 1000 / *n;
        clear(n);
        i = i + 1;
    }
    q
}

fn main() {}
// error: `/` may panic, but `per` doesn't say `with panic`
```

What it guesses of, and of what:

- **Only what the loop changes**, that the head forgot, and only an
  integer: not a `bool`, nor what a loop's frame keeps
  (docs/52-loop-frames.md), which is what it was anyway.
- **Only what's said as the loop starts.** A start that's a constant, or
  that some fact then mentions; one nothing's known of says nothing.
- **Only what a proof the first walk left undone takes**, below.
- **Only what an invariant written there could say**: not a field the
  function can't see, a range's or an `Enumerate`'s inside, which
  nothing it calls says anything of.

## Which bounds a proof takes

Guessing costs a walk of the body for each round, and a guess found not
to hold is a proof that failed, which looks at every case. So, as step
123's counts, nothing is guessed where the first walk, which guesses
nothing, proved everything; and only what a proof it left undone could
use (D3). A proof of `last < values.len()` can use a lower bound of
`values.len()`, which `values.len() >= n₀` gives, and an upper bound of
`last`; never the other two. `logic::bounds_taken` works out which: of the
goal's `lin <= 0`, an upper bound of a variable with a positive coefficient
and a lower one of a variable with a negative one; and through each fact
the proof could use, `x <= e` taking an upper bound of `x` from upper
bounds of what's added in `e`. An atom the variables' types settle, `v +
1 <= 256` of a `u8` `v`, takes nothing. Each place is guessed of only the
ways one of those takes.

## Which guesses fall the first time round

Most guesses a failed proof asks for fall at once. A proof that `s + i`
fits takes upper bounds of `s` and `i`, which a guess that each only goes
down gives; but each goes up, so at the end of the body, the first time
round, neither holds:

```rust
fn sum(a: &[u8]) -> usize {
    let mut i: usize = 0;
    let mut s: usize = 0;
    while i < a.len() {
        s = s + i; // may overflow: `sum` is `with panic`
        i = i + 1;
    }
    s
}
```

A walk with those guesses proved nothing more and cost a walk of the body,
as it did for 13 of t-fmt's: so the first walk, which guesses nothing,
tries them first. At each loop's head it reads each integer the head
forgot that a guess could be of, as a walk with guesses reads one there to
assume its guess; and at each edge back, each of those again, and what's
known there. At its end, if it left a proof undone that a guess may help,
it takes the guesses a walk with them would make, assumes each at its
head, and tries each at each edge back to it, from what was known there:
as that walk proves it, with no walk. Those that don't hold are dropped,
and the rest tried again, until none falls (`Walk::ahead`). Here `i` at
the end of the body is `i_head + 1`, with `i_head <= i₀` assumed: not at
most `i₀`. A walk with guesses is made only where one is left, or a count
may be guessed, and it doesn't guess those that fell. A variable a `for`
counts with is tried too, with its value pinned (below).

It assumes at each head what a walk with guesses would, or more:

- **Every guess left that the walk would make there.** That a value's
  start is said is asked of what's known at the head and of every guess
  at a head before it, made or not, as the walk knows those that are.
- **Of a count's variable, that it's what it was as the loop started;
  and of the iterator's `most`, that it's at most what it was then**,
  where each was known as the loop started: which says more than the
  count's guesses.

So a guess that falls here falls in that walk (lemma O4), which only
learns sooner what it would have. But for one thing: a walk with guesses
reads a count's variable and its iterator's `most` as the loop starts,
known or not, and the first walk doesn't, as what it reads there can
change what it proves. A stride's `most` is a quotient, and with it read
before each of `products_through_ranges.t`'s three strides, the proof that
`jj + TILE` fits failed. So a guess that holds only by what a count's
guesses say of a value nothing knew of as its loop started falls here,
and isn't made, where a walk with guesses could keep it. No program of
T's has one.

## A variable a `for` counts with

A variable a `for` over a bounded iterator assigns has step 123's count
guesses, that it moves by at most one with each value. Those bound it by
what it started as and what the iterator had, but say nothing of which way
it went: from 10, a variable that only goes up is still known only to be
at least 10 less what the iterator had. So it's guessed one way too, as
any value is, the ways a failed proof takes:

```rust
fn above(a: &[u8]) -> u8 with {} {
    let mut v: u8 = 10;
    let mut s: u8 = 0;
    for _x in a {
        if v < 200 {
            v = v + 1;
        }
        s = v - 10;
    }
    s
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&above(&[1, 2, 3]))?; // expect: 3
    Ok(())
}
```

A count that goes up, with an index proof that failed, takes an upper
bound and is guessed to only go down, which never holds. The first walk's
trial drops that guess, as it does any other's that falls the first time
round, so it costs no walk: the trial pins the count's variable to what it
was as the loop started, which says more than its count's guesses, and
at the edge back it's one more.

Its guess is made with every other, so a guess that holds only where its
does is kept with it. `s.x` here is `v`, so it only goes up where `v` does:

```rust
#[derive(Discard)]
struct Seen { x: u8 }

fn both_above(a: &[u8]) -> u8 with {} {
    let mut v: u8 = 10;
    let mut s = Seen { x: 10 };
    for _x in a {
        if v < 200 {
            v = v + 1;
        }
        s.x = v;
    }
    (v - 10) / 2 + (s.x - 10) / 2
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&both_above(&[1, 2, 3]))?; // expect: 2
    Ok(())
}
```

From 0.138.0 to 0.139.0 a counted variable was guessed one way in a
second stage, once a walk of the first had found which way it went (D4):
there `s.x`'s guess had fallen in the first, where `v` had only its count's
guesses, and `s.x - 10` couldn't be proved. Nor could `v - 10` after four
loops, one in another, each over a range and each changing `v` (`deep`, in
`tests/t/one_way.t`), which now takes two walks with guesses.

## What a walk after another doesn't try

A walk with guesses that finds one doesn't hold is followed by one without
it, which assumes the same guesses but those: no more. So a proof that
failed in the walk before, which knew more, nearly always fails again, and
isn't tried (`Guesses::failed`, `Walk::operator_proof`, lemma O3). Where
proofs fail for want of what no guess says, `n * i` of a parameter `n` that
could be anything, each walk again tried each of them, and nearly all of
their time went to those proofs, a failed proof costing far more than one
that succeeds: it looks at every case. Of 300 random loops of
`scripts/loops.py`, the walks after the first with guesses took 13.5 s of
48.7, one at a time.

Not always: the logic makes at most 64 lemmas of products in a proof,
and until 0.139.2 it made them product by product, so what a guess said
could take them before the one a proof needed, which fewer facts left
room for. Here the guess that `a` goes up by at most one with each `_i`
falls, as `a` doubles; but in the walk that made it, its bound of `a`,
`a <= a₀ + m₀ - it.most()`, made products of `m₀` and of `it.most()`
with `100 / a`'s quotient, beside `n * n`, and their lemmas took all 64
before those of `b >= b₀` and `b₀ == 1`, which bound `100 / b`. The walk
without it would prove `+` fits, and didn't try. 0.139.0, which tried
again, took it, and 0.139.1 didn't. Past 64, the logic now makes the
lemmas of equations, and of inequalities of one variable or none, before
those of inequalities of more (D9), and the walk that made the guess
proves it:

```rust
fn halves(n: usize, _c: { c: &[u64] | c.len() == n * n }) -> u64 with {} {
    let mut a: u64 = 1;
    let mut b: u64 = 1;
    for _i in 0..n {
        let mut j: usize = 0;
        while j < n {
            if a < 1000 {
                a = a * 2;
            }
            if b < 1000 {
                b = b * 2;
            }
            j = j + 1;
        }
    }
    100 / a + 100 / b
}
```

Of 1,500 random loops whose guesses fall a walk at a time
(`scripts/guess_loops.py`, seed 30), 37 had a proof that wasn't tried and
would have succeeded, 50 in all, and two of those 37, this one's kind,
were refused that 0.139.0 took (retrospective 30). Each had hit a limit in
the walk before: of the 2,829 not tried that had failed short of one, in
those programs and 300 of `scripts/loops.py`'s, none would succeed. With
the lemmas past 64 by their bounds' variables, one of the 1,500 has such a
proof, two in all, each of which failed in the walk before on a number too
big for the logic: it leaves out a constraint whose numbers don't fit, and
more facts can make one so. That program is refused anyway, for a product
that can overflow. 14 are kept that 0.139.1 refused, the two 0.139.0 took
among them, and none is refused that either took. No program of T's has
one. Trying again what hit a limit isn't cheap, though: it costs nearly
what trying everything again did (D8).

## What the interpreter checks

A one-way guess that's kept is checked by the interpreter as a count is
(docs/123-counts-inferred.md, "What the interpreter checks"): `starts`
keeps `t` where the loop's entered, and `guessed` compares it at the head,
each time round. `t mono` prints them, of `halve`'s `r`, `_3`:

```text
        starts _3;
    ...
        guessed _3 >= what it started as;
```

A measure is the measure of the place's type in each copy, as a count's
`most` is, so code generic in what a list holds is checked at each type
it's given. A field through a reference is read through it, and one that
nothing's in yet, or that's moved, is not checked until the loop starts
again. A guess that fails stops the program at the head:

```text
type soundness violated: the invariant guessed of a loop, that `r` only
goes up, doesn't hold at the loop's head: it was 1 as the loop started,
and is 0
```

## Why it's sound

- **Lemma O1 (a one-way guess kept is an invariant).** As step 123's
  lemma G1: the walk that's kept assumed, at each head, the guesses of it
  it didn't refute, and proved each at every edge back to the head. It
  holds as the loop starts with equality: `t₀` is the variable of `t` in
  the state that reaches the head from outside, before the head forgets
  `t`, and so a value the loop doesn't change; the head gives `t` a new
  variable, of which the guess is said. A place read at the head and at
  each edge back is read the same way, the same place and measure, so it
  names the same value; one that's moved, or a measure of what isn't
  there, isn't an integer, and a guess of it isn't proved.
- **Lemma O2 (what's asked doesn't change what's kept).** Which bounds a
  failed proof takes, and which places are near what the loop changes and
  seen here, decide only which guesses are made. Each that's made is proved as any other, and
  the walk kept is one walk's whole, as lemma G2 says. Asking for fewer
  guesses can prove less, never more than what holds.
- **Lemma O3 (what failed in the walk before isn't tried).** A proof
  said to have failed, and not tried, is never unsound: the operator is
  one that may panic, as where it's tried and fails, and what the walk
  keeps is one walk's whole, of lemma O1's kind. That it would nearly
  always fail: each walk with guesses after the first assumes the guesses
  of the walk before it but those found not to hold, and as lemma O4 says
  of the first walk's trial, goes the way that walk did and knows at each
  point no more than it knew there. Outside a closure, whose body is
  walked again at each call with what that call knows, an operator is
  proved once a walk, at one point. But the logic isn't monotone in what
  it knows: it makes at most 64 lemmas of products a proof, and gives up
  on a number too big for it, or on too many cases, so fewer facts can
  prove what more didn't, which the walk then doesn't try ("What a walk
  after another doesn't try"). `programs_check_the_same_every_way` tries
  each again, of every program in `tests/t`, and none is proved, nor any
  of T's programs' or of the 300 random loops'; of 1,500 that
  `scripts/guess_loops.py` makes, 50 in 37 were, each one that hit a
  limit in the walk before (retrospective 30), and 2 in 1 are since the
  lemmas past 64 are those of the fewest variables (D9), each a number
  too big for the logic. What its message says of why the proof
  failed is what the walk before found, which can differ: of the random
  loops', 37 of 1,978.
- **Lemma O4 (what falls the first time round falls in a walk).** A
  walk with guesses goes the way the first walk did, and knows at each
  edge back no more than what the first knew there and what its guesses
  say at the heads before: it reads at each head no more than the first
  read, a join keeps what each path knew under that path's own condition
  (lemma J1 of docs/61-proof-search.md), and a branch its guesses rule
  out is one where what's known with them is contradictory, where every
  goal holds.
  The first walk's trial assumes at each head every guess the walk would
  make there that it hasn't found falls, and more, as above: so a guess it
  can't prove at an edge back, of what it read there, from those facts,
  the walk can't prove from fewer, and drops; but where the walk's count
  guesses say what the trial's don't, of a value nothing knew of as its
  loop started. By lemma O2, which guesses are made decides only which
  are kept, whichever the trial drops: it changes how many walks that
  takes, and the walk kept is one of lemma O1's.
- **The interpreter reads what's there.** As lemma G5: a place a guess
  is of is an integer, or what a measure's of, read without a borrow
  check or a refinement, and only where there's a value; the statements
  are added once the borrow checker and drop elaboration are done, and
  the C is the same.

The tests are `tests/t/one_way.t`, of day 8's copy, a power of two, an
index counted down, a field, a list grown in a `loop`, a count that only
goes up, code generic in what a list holds, a closure's body, a
bounded iterator's `most()` in code generic in the iterator, a guess that
holds only where a count's does, one at an inner loop that holds only
where the outer loop's count does, and one whose start is said only by a
guess before it, each refused on 0.137.0, and a field that goes up only as
a counted variable does, and a counted variable four loops deep, each
refused on 0.139.0; and `err_soundness_one_way_*.t`: a list popped, a
value set below where it started, one that goes up and down, down at a
`continue`, or lent to a call that says nothing of it, a guess that held
only from one that doesn't, and a counted variable that goes up and then
down. `tests/generated/one_way.rs` changes a variable, a field, an index
down and a list's length with eighteen bodies, in a `for`, a `while` and
a `loop`: each accepted only where it holds, the interpreter's oracle
checking those run; one accepted wrongly divides by 0 or reads past an
end. The interpreter's check has a test of its own, in `guesses.rs`: a
value the checker proved only goes up, made in its MIR to go down, is
stopped at the head, of a variable and of a field. And
`failed_proofs_guess_only_what_they_take`, in `tests/proof_work.rs`,
bounds the work of loops whose proofs fail closely enough that guessing a
range's fields, or a count one way it didn't go, passes it; and
`guesses_that_fall_first_time_round_take_no_walk`, of `sum` above, a
loop of what nothing knew of as it started, and `halve`, closely enough
that a walk more passes it; and
`what_failed_in_a_walk_before_is_not_tried_again`, of sums that can
overflow in a function that may panic, closely enough that trying them in
each walk passes it.

## What it costs

`t check` of t-fmt's `main.t`, best of 15, run in turn: 0.783 s on
0.137.0, 0.814 s on 0.138.0 (this step's pull request said 0.796 and
0.800, of fewer runs; retrospective 29). It walked 15 more of t-fmt's
bodies again, none of which proved more for it. Since 0.138.2, whose first
walks try the guesses first time round, 13 of them aren't walked again,
and two are walked once where they were twice; t-fmt's C is the same to
the byte. Its check, best of 15 and median, 0.791 s and 0.808 on 0.138.2,
0.818 and 0.833 on 0.138.1, 0.777 and 0.794 on 0.137.0; its CPU time,
3.50 s, 3.71 and 3.48 (medians). Of `fn main() {}` and t-chess, within a
few milliseconds of 0.137.0's. Three enumerated loops, one in another,
whose sum can overflow, checked in 1.01 s on 0.137.0 and 1.72 s on
0.138.1, five walks where there were three; three again since 0.138.2, as
six guesses of what the iterators have left fall the first time round, and
they check in 1.05 s. 300 random loops of `scripts/loops.py` (seed 29):
83 s on 0.137.0, 113 on 0.138.1, 93 on 0.138.2, each with the verdict it
had; what's left is the walks where a guess holds, or falls only once
another has.

Since 0.139.1, whose walks after another don't try again what the one
before failed, and which guesses a counted variable one way in the same
walk as every other value, the random loops check in 87.0 s, 87.1 on
0.137.0 and 103.0 on 0.139.0, each with the verdict it had. One at a time,
0.139.0's second stage had taken 5.3 s of 47.4, the first walk's trial 1.6
and the one-way guesses that held 2.6; and the walks after the first with
guesses 13.5, nearly all of it proofs that failed again. t-fmt's check,
best of 15 and median, 0.839 s and 0.858, 0.859 and 0.880 on 0.139.0,
0.802 and 0.822 on 0.137.0; its CPU time 3.59 s, 3.68 and 3.52 (medians).
What's left of t-fmt's is step 131's libraries, `fn main() {}` taking 160
ms on one thread where it took 142, and 17 bodies whose walks with guesses
prove what 0.137.0's did, but with one-way guesses that hold, about 40 ms
of 2 s on one thread. Of `fn main() {}`, t-chess and `t build --emit-c`,
within a few milliseconds of 0.139.0's.

Since 0.139.2, whose lemmas past 64 come by their bounds' variables (D9),
the random loops check in 125.0 s, 124.5 on 0.139.1, and the 1,500 of
`scripts/guess_loops.py` in 509.0 s, 507.7, 14 of them kept that 0.139.1
refused; t-fmt's check, best of 15 and median, 1.179 s and 1.199, 1.188
and 1.199 on 0.139.1, and `fn main() {}`'s, t-chess's and
`t build --emit-c`'s within a few milliseconds of 0.139.1's. These ran on
a busier machine than those above, which took half as long again for
each.

## What it doesn't do

- **What a count says of what nothing knew of, the first time round**: a
  one-way guess that holds only from what a count's guesses say of a
  variable, or of what the iterator has left, that nothing knew of as the
  loop started falls in the first walk's trial, and isn't made (lemma O4).
- **A counted variable's way at an outer loop, the first time round**:
  where a failed proof takes both bounds of a variable that loops one in
  another count with, that it only goes down holds the first time round
  at each outer loop, as the first walk's trial pins it at the inner, and
  falls a loop a walk: `failed_proofs_past_two_enumerated_ranges` takes
  four walks with guesses where 0.139.0 took two, and past `GUESS_WALKS`
  what the first walk knew is kept.
- **Two values together**: `i + j == n`, `order.len() == i`,
  `sorted.len() + h.len() == n` and `best < j` tie two values the loop
  changes, which one-way guesses don't. They're still written.
- **A loop's note**: where a one-way guess falls, the note at the loop is
  the one it was, that facts from before it aren't assumed. A count's
  says which guess fell and where; a one-way guess's could too.
- **A start nothing's known of**: a parameter with no fact, a value read
  from what the loop doesn't change, isn't guessed of.
- **What fewer facts prove, after a walk that knew more**: a proof that
  failed in the walk before only as a number got too big for the logic,
  which what a guess that fell said can make so, isn't tried again: two in
  one of `scripts/guess_loops.py`'s 1,500, a program refused for another
  operator anyway (0.139.2). Nor one whose lemmas the guess still pushed
  past 64, with bounds of as few variables as those the proof needs.

## Decisions

- **D1 (owner's): one way.** Each value is guessed to only go up, and to
  only go down. Rejected: keeping the facts from before the loop that are
  of what it changes, `last < values.len()` itself, which is the same
  where it holds but says nothing of a value no fact mentions yet; and
  both, which costs more and finds nothing more in T's programs.
- **D2 (owner's): every value a loop changes.** Variables, fields and
  measures of what it lends, in `for`, `while` and `loop` alike. Rejected:
  measures of what's lent alone, which is what day 8 needed and leaves
  t-life's `r >= 1` and `rand`'s `i <= s.len()` written.
- **D3 (Claude's): what a failed proof takes.** A place is guessed of
  only the ways a proof the first walk left undone could use. Guessing
  each place both ways cost t-fmt's check 10%, nearly all of it guesses
  that fell, of directions no proof could use.
- **D4 (Claude's, 0.139.1): a counted variable in the same walk.** It's
  guessed one way with every other value, and the first walk's trial drops
  the way it didn't go (D7). From 0.138.0 to 0.139.0 it was guessed in a
  second stage, once a walk had found which way it went, as before the
  trial, guessing it with its count cost t-fmt's check 10% more: every
  count that goes up, with an index proof that failed, guessed that it
  only goes down, which cost a walk. The second stage cost a walk of 88 of
  the 300 random loops' bodies, none of which proved more, and a proof at
  each edge back of which way each went; and it refused `both_above`.
  Rejected: never guessing it one way, which is cheapest and leaves
  `above` refused; and finding which way it went only in the first
  stage's last walk, from what was known at each edge back, which saved a
  little of that.
- **D5 (Claude's): only what an invariant written here could say.** Not a
  field the function can't see: an iterator's inside, a range's `start`
  and `end`, is changed by `next`, whose `ensures` are of measures, so a
  guess of it never holds and costs a walk.
- **D6 (Claude's): the interpreter checks them.** As step 123's D6.
- **D7 (Claude's, 0.138.2): the first walk finds what falls the first
  time round.** Its trial assumes each guess left, and pins only a
  count's values, so what falls there falls in a walk (lemma O4); and it
  tries again until none falls, as Houdini does. Rejected: pinning every
  value to what it was as its loop started, which says more than the
  guesses and hides what falls where an inner loop's value is pinned;
  testing which way each value went in every first walk, a proof at each
  edge back of every loop, most of which fail nothing; patterns in the
  MIR, as `i = i + 1`, which miss `fits`'s `width - n`, with `n` maybe 0;
  and reading what a count's guesses read before each loop, as a walk
  with guesses does, which made a proof of `products_through_ranges.t`
  fail.
- **D8 (Claude's, 0.139.1): what failed in the walk before isn't tried.**
  Lemma O3. Rejected: trying again, before a walk, each proof that failed
  with the guesses it would add, and walking only if one holds, which cost
  the random loops 11 s, as much as the walks it saved, as a failed proof
  costs what it did in the walk; taking only the bounds the goal itself
  takes, not those a fact passes on (`bounds_taken`), which cut the random
  loops' second-stage walks but misses a bound a fact gives, as
  `acc₁ == acc + n * i + i` with `acc₁ <= MAX` bounds `i`; and not trying
  only a proof that failed short of a limit, which saved a quarter as
  much, as most of the time is in those that hit the limit of cases or of
  constraints. Retrospective 30 kept it, though fewer facts can prove what
  more didn't ("What a walk after another doesn't try"): trying again what
  hit a limit took 300 random loops 111 s, where not trying took 95 and
  trying everything 116; and trying only a question other than the walk
  before's tries nearly all, as the guess that fell is among the facts
  nearly every one is asked of.
- **D9 (Claude's, 0.139.2): past 64 lemmas, by their bounds' variables.**
  Where a case has more lemmas of products than the 64 the logic makes,
  those of equations and of inequalities of one variable or none come
  first, in the order they came in, then those of inequalities of two, and
  so on: a lemma's class is the most variables of its bound and of the
  bounds of the lemmas that made its product, an equation's counted as one
  (`logic::plan`). So what a count's guess says,
  `a <= a₀ + m₀ - it.most()`, of three, can't push out `b₀ == 1`, and a
  case whose inequalities are each of one variable or none has the lemmas
  it had. One with 64 or fewer has them in the order it had them. A
  scratch build that made each case's lemmas both ways found the same
  lemmas of the same products in all but 2 of the 149,509 cases with
  products in `tests/t`'s programs, both `halves`'s, and in all but 2,214
  of 77,850 in 300 random loops of `scripts/loops.py`. The C of every
  program of T's and of `tests/t` is what 0.139.1 made, to the byte, but
  `one_way.t`'s. Of the random loops, each function's effects inferred, so
  that every proof that fails is a check in its C, `scripts/loops.py`'s
  300 have the checks they had; of `scripts/guess_loops.py`'s 1,500, 31
  have 32 checks fewer, and one has two more and one fewer, as none of its
  loops' guesses is kept where 0.139.1 kept 18: the lemmas past 64 are
  others, which can fail a proof those proved. Rejected: an equation
  counted by its variables, which put t-mnist's `rows == end - start`, of
  a matrix whose length is `rows * cols`, after the inequalities of one
  variable, and refused its `correct`; the variables a lemma's path brings
  in, added up, which put the constant bounds of the products the first
  lemmas made, mostly their types', before the bounds of one variable of
  those in the atoms: one of the random loops had its cases' 64 lemmas of
  15 products where they'd been of 10, proved nothing more, and checked in
  1.54 s, from 1.16; every case's lemmas by class, which changes the order
  of the constraints of every proof with products, and with it which
  numbers get too big, as the second try of docs/128-step-by.md's P2 says;
  more than 64, as the bounds a guess adds can take any number; and trying
  again a proof that hit the limit of lemmas in the walk before, which
  costs what trying again every limit does (D8), and leaves the walk with
  the guess to fail what it could prove.

## Exercises

1. Write a loop whose value only goes up, but where the guess is refuted
   in the first walk with guesses and kept in the second. What made it
   fall the first time?
2. Which bounds of `x`, `y` and `z` does a proof of `x + 1 <= y` take,
   from the fact `y == 2 * z`? Check with `logic::bounds_taken`'s rule.
3. A loop sets `r = 1` on one path and doubles it on the other, from 1.
   Is `r >= r₀` kept? And if `r` started at 5?
4. Write the invariant `i + j == n` would need for a loop that moves `i`
   up and `j` down together, and say why one-way guesses can't find it.
5. `t mono` a function whose loop pushes to a list, and find the `starts`
   and `guessed` of its length. Which measure symbol does it name, in a
   function generic in what the list holds?
6. In `sum`, which guesses does the first walk try, and at which edge
   back does each fall? Give it a value that only goes down, read before
   the loop and in a proof that fails: how many walks does it take now?

## Reading

- Flanagan and Leino, *Houdini, an Annotation Assistant for ESC/Java*
  (2001): candidates, refuted and dropped.
- Bradley and Manna, *The Calculus of Computation* (2007), chapter 6:
  inductive assertions, and strengthening them.
- Cousot and Halbwachs, *Automatic Discovery of Linear Restraints Among
  Variables of a Program* (1978): where one-way facts are what widening
  keeps of an interval, and relations between two variables what it takes
  polyhedra to find.
