# Step 117: what `enumerate` counts

Code: `Enumerate::index` and `Enumerate`'s `next` (`core/iter.t`), which
say what index it gives; `Walk::moves` (`src/check/refine/items.rs`),
which bounds a sum of two of an iterator's measures as it bounded one;
`Walk::make_items`, which gives an adapter what its own signatures say
too; `chars`, `lines` and `split_whitespace` (`core/str.t`), which say
how much they start with; and `Walk::counted`
(`src/check/refine/diagnostics.rs`), what a message says of a count kept
by hand in a `for`.

Advent of Code's third day, in t-aoc26, numbered a slice's values with
`enumerate` and took the index from the slice's length. Its loop could
count without panicking since step 96, but the index wasn't known to be
less than the length, so the subtraction might overflow:

```rust
fn remaining(s: &[u8]) -> usize with {} {
    for (x, byte) in s.iter().enumerate() {
        if *byte == b'#' {
            return s.len() - x; // on 0.124: `-` may panic
        }
    }
    0
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&remaining(b".#.."))?; // expect: 3
    Ok(())
}
```

A loop over `0..s.len()`, indexing `s[x]`, was accepted: a range says that
what it gives is below its end. `enumerate` said nothing of its index.

## What it gives is less than what it had

`Enumerate` has a measure now, `index()`, the index of the next value it
gives. `enumerate` starts it at 0, and `next` says the index it gives is
that one, and that it goes up by one with each value it gives, and only
then:

```text
fn enumerate(self) -> { e: Enumerate<Self> | e.index() == 0 }

fn next(&mut self)
    -> { r: Option<{ p: Self::Item | p.0 == old(self.index()) }>
         | r.is_some() == (self.index() > old(self.index())) }
ensures
    self.index() <= old(self.index()) + 1,
```

Of a bounded iterator, each value `next` gives takes at least one off
`most()`, which never grows (`BoundedIterator`'s law, docs/92). So
`index() + most()` never grows either: each value adds one to the first
and takes at least one off the second. Each index it gives is
`old(self.index())`, and `old(self.most())` was at least one, so the
index is less than what that sum was where it started: `0 +
s.iter().most()`, which is `s.len()`.

What every value an iterator gives has is its *item invariant*
(docs/82-item-invariants.md), and that's where this is known: the checker
works out from an iterator's own signatures which of its measures only
come down, or only go up, and bounds each value it gives by where those
were when it was made. Now it does the same of a sum of two measures,
where neither alone is bounded: `index()` only goes up. And it does it of
an adapter as of any iterator: `Enumerate`, `Map` and `Filter` got their
item invariants only from what they're made of (lemmas I3, I4), and
`Enumerate`'s own signature says more now.

So any iterator of the program's own whose measures are bounded only
together gets it too: here `up()` goes up by at most one with each value,
and `most()` down by at least one, which `BoundedIterator`'s law says:

```rust
#[derive(Discard)]
struct Count { up: usize, left: usize }

impl Count {
    fn new(n: usize) -> { c: Count | c.up() == 0 && c.most() == n } { Count { up: 0, left: n } }

    #[measure]
    fn up(&self) -> usize { self.up }
}

impl BoundedIterator for Count {
    #[measure]
    fn most(&self) -> usize { self.left }
}

impl Iterator for Count {
    type Item = usize;
    effect e = {};

    fn next(
        &mut self,
    ) -> { r: Option<{ v: usize | v < self.up() }> | r.is_some() || self.up() == old(self.up()) }
    ensures
        self.up() <= old(self.up()) + 1,
    {
        if self.left == 0 || self.up == core::num::greatest::<usize>() {
            return None;
        }
        let v = self.up;
        self.up = self.up + 1;
        self.left = self.left - 1;
        Some(v)
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let a = [1u8, 2, 3, 4, 5];
    let mut last = 0;
    for v in Count::new(5) {
        last = a[v];
    }
    out.line(&last)?; // expect: 5
    Ok(())
}
```

What `next` says of what it gives is read too, of a new value, where only
its postconditions were: `Enumerate`'s says its index went up only if it
gave a value, which no postcondition can say, as they can't name the
result.

The index is below the slice's length after `skip` and `filter`, which
give what `enumerate` gave, and in a `while let` over it, or with a value
taken in the body. Another slice as long can be indexed with it, and one
added to it:

```rust
/// Where `a` and `b` last agree, counting from 1, or 0.
fn last_same(a: &[u64], b: { b: &[u64] | b.len() == a.len() }) -> usize with {} {
    let mut n = 0;
    for (i, x) in a.iter().enumerate() {
        if *x == b[i] {
            n = i + 1;
        }
    }
    n
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&last_same(&[1, 2, 3], &[1, 0, 3]))?; // expect: 3
    Ok(())
}
```

A count of the values they agree at, `n = n + 1`, isn't proved there:
nothing ties `n` to the index (see "A count kept by hand").

## A string's iterators, from the start

`chars`, `lines` and `split_whitespace` say how many they have at most
since step 110, but not how many they start with. Now each says it's the
string's length in bytes, which a value of each takes at least one of:

```text
fn chars(&self) -> { c: Chars | c.most() == self.len() }
fn lines<'a>(&'a self) -> { l: Lines<'a> | l.most() == self.len() }
fn split_whitespace<'a>(&'a self) -> { w: SplitWhitespace<'a> | w.most() == self.len() }
```

So a line's number is less than the string's length:

```rust
fn widest(s: &str) -> usize with {} {
    let mut at = 0;
    let mut w = 0;
    for (i, l) in s.lines().enumerate() {
        if l.len() > w {
            w = l.len();
            at = s.len() - i;
        }
    }
    at
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&widest("a\nbcd\nef"))?; // expect: 7
    Ok(())
}
```

## A count kept by hand

The same day counted a grid's rows by hand, and couldn't prove the count
didn't overflow:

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

(Step 123: accepted, as the checker infers the invariant below,
docs/123-counts-inferred.md.)

`s.lines().count()` is accepted, and so is `enumerate`'s index: each is
tied to what the iterator has left. A count in the loop's body isn't, and
a `for`'s invariant is what says it (docs/84-counting.md). The message's
note at the `for` says so now, where the count adds one in a `for` over a
`BoundedIterator`:

```text
note: `height` counts in this `for`, but nothing ties the count to what the
iterator has left, as `count()` and `enumerate()` do: count with one of
those, or name the iterator and say it: `for .. in it: .. invariant height
+ it.most() <= core::num::greatest::<usize>()`
```

which is accepted:

```rust
use core::num::greatest;

fn count_lines(s: &str) -> usize with {} {
    let mut height: usize = 0;
    for _line in it: s.lines() invariant height + it.most() <= greatest::<usize>() {
        height += 1;
    }
    height
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&count_lines("a\nb\n"))?; // expect: 2
    Ok(())
}
```

A count of another integer type gets the first half: `most()` is a
`usize`. And a loop over an iterator that isn't bounded, whose `count()`
would panic too, gets the note any loop gets.

## Why it's sound

- **Lemma S1 (a sum of measures is bounded as a measure is).** Lemma I2 of
  docs/82 bounds each measure every method of an iterator's protocol
  moves one way: by induction on the calls, every state it gets to has
  the measure within its bound at the first. Nothing in that induction is
  about the measure but that it's a function of the iterator's value (F1
  of docs/52), and that each method, given any state, leaves one where
  it's moved the right way. A sum of two measures is a function of the
  value too. The walk proves it moves one way under each method, at once,
  for new values of the state before, the state after and what's given,
  with only what the method says of them (`moves`): so it holds of every
  call, on every iteration, at any state. Every method of the protocol
  must keep it, `next_back` too (`err_soundness_items_sum_back.t`).
- **Lemma S2 (what a method gives).** A method's result refinement holds
  of what each call gives, proved where the method is checked, as its
  postconditions are. So it can be assumed in `moves` of a new value for
  the result, as the postconditions are of new values for the states:
  each call's result is one such value.
- **Lemma S3 (an adapter's own signatures).** An item invariant is a fact
  of every value an iterator gives. An adapter's from what it's made of
  (I3, I4) and its own from its signatures (I2) are both such facts, so
  both together are one too. The checker had used the second only for an
  iterator the first said nothing of; it's added now where the
  signatures bound a measure, as `Enumerate`'s do.
- **Lemma E1 (`Enumerate` says what it does).** `index()` is the private
  field `next`, which only `enumerate` and `next` write; each signature
  is proved of its body when core is checked, as any. So are those of
  `chars`, `lines` and `split_whitespace`.
- **The message only reads.** `Walk::counted` looks at what the walk
  already found, the `for`'s iterator and its type, and adds no fact.

The tests are `tests/t/enumerate_index.t`, the third day's `remaining`
and the index after `skip`, `filter`, in a `while let` and with a value
taken in the body, of a slice, an array, a list and a string's three
iterators, each refused on 0.124.0; `items_sum.t`, an iterator of the
program's own bounded by a sum; and `err_soundness_enumerate_index_*.t`
and `err_soundness_items_sum_*.t`: the iterator given another in the
loop, one of two after an `if`, a sum that grows, and a sum that `next`
keeps and `next_back` doesn't. `tests/refinement_diagnostics.rs` checks
the note: named and unnamed iterators, a `u32` count, and none for an
unbounded iterator or a sum that isn't a count.

## What it doesn't do

- **Code generic in its iterator.** `fn f<I: ExactSizeIterator>(it: I)`
  doesn't know `enumerate`'s index is less than `it.len()`: the checker
  reads an iterator's own signatures only at a type it knows, where it
  knows which impls are its protocol's.
- **A count kept by hand** is explained, not proved. An invariant
  inferred for it, as Houdini infers one from candidates, `n + it.most()
  <= ` what that was at the start, would prove it; that's for when loops
  need more than counts. (Step 123: it's inferred,
  docs/123-counts-inferred.md.)
- **A difference of two measures, or a sum of three,** isn't bounded:
  nothing needs one, and each is more to prove, once for each iterator
  type a program uses.

## Decisions

- **D1 (Claude's): in the item invariant, not in `enumerate`'s
  signature.** A postcondition of `Enumerate`'s `next` that holds only
  where its iterator is bounded, `ensures .. where I: BoundedIterator`,
  isn't something a signature can say (docs/93 lets only a field's
  refinement end `where`), and saying it would be a step of its own. The
  item invariant already bounds what an iterator gives by its measures;
  bounding a sum of them is the same induction (S1), and an iterator of
  the program's own gets it too.
- **D2 (Claude's): sums of two, kept only where its measures alone don't
  bound them.** A sum of two measures each bounded the same way says
  nothing more, and checking it at each call would cost.
- **D3 (Claude's): `index()` is exported.** A program can say what it
  needs of the index in an invariant of its own, `it.index() + it.len()
  == s.len()`, where the checker doesn't work it out.
- **D4 (Claude's): the message names the invariant.** The one a count
  needs is always the same, so the note writes it out, with the name the
  `for` gave its iterator.

## Exercises

1. Why must every method of the protocol keep the sum, and not only
   `next`? Write an iterator whose `next_back` grows it, and the program
   that would be accepted and wrong if only `next` were asked.
2. `Enumerate`'s `next` says its index stays where it was when it gives
   `None`. What would go wrong if it said nothing then?
3. Write `enumerate` of `zip` of two slices' iterators: is the index
   known to be less than either length? What would `zip` have to say of
   the `most()` it starts with, and where `self`'s and `other`'s types
   differ, of which trait would that be a law?
4. A count kept by hand that adds two, `n += 2`, in a `for` over a
   slice's iterator: write the invariant that proves it doesn't overflow.

## Reading

- Flanagan and Leino, *Houdini, an Annotation Assistant for ESC/Java*
  (2001): invariants inferred from candidates, such as a count bounded by
  what's left.
- Denis, Jourdan and Marché, *Creusot: a Foundry for the Deductive
  Verification of Rust Programs* (2022): what an iterator has produced,
  `produced`, of which `enumerate`'s index is the length.
- Rust's `Iterator::enumerate`, whose index is `usize` and whose
  `Enumerate::next` wraps nothing: it may overflow, in principle, and
  debug builds check.
