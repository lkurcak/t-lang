# Step 131: queues, heaps and chains

Code: `Iterator::chain`, `Chain`, `once` and `Once` (`core/iter.t`);
`alloc::deque::Deque` (`alloc/deque.t`) and `alloc::heap::Heap`
(`alloc/heap.t`); `Signature::joins` and where
`protocol_methods_harmless` asks it (`src/check/refine/sources.rs`), and
`Walk::sealed_in_result` (`src/check/refine/items.rs`).

Advent of Code's tenth day, in t-aoc26, searched a graph breadth first,
keeping its queue in a `List` with an index of the next to take, as
nothing took a value off a list's front in constant time. It searched
another by least estimate first, keeping its frontier in a `Map` whose
keys held the estimate and the whole state, so that two states of the
same estimate could both be in it. And its parser called `next()` by
hand, as nothing put one more line, an empty one, after `lines()`. Now:

```rust
use alloc::deque::Deque;
use alloc::heap::Heap;
use alloc::list::List;
use core::iter::once;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    // First in, first out: the order a breadth-first search visits in.
    let mut q: Deque<u8> = Deque::new();
    q.push_back(1);
    q.push_back(2);
    q.push_front(0);
    let mut seen: List<u8> = List::new();
    while let Some(x) = q.pop_front() {
        seen.push(x);
    }
    out.line(&seen.join(" "))?; // expect: 0 1 2
    // Least priority first; what goes with each is never compared.
    let mut h: Heap<u32, &str> = Heap::new();
    h.push(3, "far");
    h.push(1, "near");
    h.push(2, "middle");
    while let Some((p, v)) = h.pop() {
        out.line(&f"{p} {v}")?;
    }
    // expect: 1 near
    // expect: 2 middle
    // expect: 3 far
    // A blank line after the last, so the end closes a paragraph as a blank
    // line does.
    let mut lines: usize = 0;
    let mut paragraphs: usize = 0;
    for line in "a\nb\n\nc".lines().chain(once("")) {
        if line.is_empty() {
            paragraphs = paragraphs + 1;
        } else {
            lines = lines + 1;
        }
    }
    out.line(&f"{lines} lines, {paragraphs} paragraphs")?; // expect: 3 lines, 2 paragraphs
    Ok(())
}
```

## A queue with two ends

`alloc::deque::Deque<T>` takes values in and gives them out at either
end, each in constant time: `push_back` and `pop_front` make it a queue,
first in first out, and `push_front` and `pop_back` are the other ends,
as a search whose edges cost 0 or 1 wants, putting the first at the front
and the second at the back. `d[i]` is the value `i` places from the
front, `get`, `front` and `back` see one, `iter()` gives them front to
back and from the back, `for x in d` takes them out, and `collect` makes
one. Its values are in a buffer used as a ring: from a slot `head` to the
buffer's end, and on from slot 0. When it's full it doubles the buffer, as
a `List` does, and moves the values that went round to slot 0 to after the
old end, which they follow; so a push takes constant time on average.

`as_slices()` gives its values as two slices, those up to the buffer's end
and those that went round, one of which may be empty: `iter` goes through
them, and a program can too.

It's written over `RawBuf`, as `List` is, so it has `unsafe` blocks, each
saying what it counts on of the deque's invariant: the `len` slots from
`head` on, going round, hold values, and the rest don't. Where a value is
is `at(i)`, one function, which the checker proves gives a slot in the
buffer: `head + i` where that's before the end, `i` less the room to the
end where it isn't. That `head` and `len` are at most the buffer's
capacity are refinements of its fields, so each method proves it keeps
them.

## A heap of priorities

`alloc::heap::Heap<P, V>` holds values, each with a priority, and gives
back one of least priority first: `push(p, v)` puts one in, `pop()` takes
out a pair `(p, v)` whose `p` is no greater than any other's, and
`peek()` sees it. Only priorities are compared, so a value needn't be
`Ord`, nor be compared when two have the same priority, which a search's
frontier has often: which of those comes out first isn't said. Its pairs
are a list in which each one's parent has a priority no greater than its
own, a binary heap, so `push` and `pop` each move one pair along a path of
the tree, in time logarithmic in how many it holds. `from_list` makes one
of a list in linear time, `into_sorted` gives its pairs least first, and
`collect` makes one of pairs.

It's safe code over `List`, as t-libs' `heap` was, which it replaces.

## One iterator after another

`a.chain(b)` gives what `a` gives until `a` gives `None`, and then what
`b` gives, of iterators of the same items, as Rust's. It asks `a` for no
more once `a` has said `None`, so an iterator that would give more after
one `None` gives nothing more. Of two double-ended iterators it's double
ended too: from the back, it gives `b`'s values, then `a`'s, and each value
is given once, from whichever end gets to it first.

`core::iter::once(v)` gives `v`, and then nothing: an `ExactSizeIterator`
of length 1, from either end, so `once(v).enumerate()` can't panic.

A chain is no `BoundedIterator`: its two iterators may together have more
values than a `usize` counts, as two ranges of `usize`s each as long as a
`usize` counts do. So `enumerate` of a chain may panic, which a function
that can't must not call; Rust's `Chain` isn't an `ExactSizeIterator`
either, for the same reason.

## What `chain` lets an iterator get

The walk knows what an adapter gives from what it holds: `(0..8).rev()`
gives values below 8 (docs/82-item-invariants.md). That rests on lemma I4′
of docs/83-sources.md: an adapter's methods, which may be any of
`Iterator`'s and `DoubleEndedIterator`'s, its own or the trait's, get the
items of an iterator they hold only from its protocol, and give the
closure they hold only those. Where a method of the traits could get one
from somewhere else, the walk takes no adapter's items to be known
(`protocol_methods_harmless`), as an impl overriding it could give what
it got to the closure it holds.

`chain`'s bound, `J: Iterator<Item = Self::Item>`, says that what another
iterator gives is of the same type as `Self`'s items. An impl's own
`chain` could get a value of it from `other` and give it to the closure it
holds, which the walk, at the call that made the adapter, had walked
knowing it's given what `0..8` gives:

```rust,error
mod m {
    #[derive(Discard where I: Discard, P: Discard)]
    pub struct Mine<I, P> { iter: I, p: P }

    pub fn mine<I: Iterator, P: FnMut(&I::Item)>(iter: I, p: P) -> Mine<I, P> { Mine { iter, p } }

    impl<I: Iterator, P: FnMut(&I::Item)> Iterator for Mine<I, P> where I::Item: Discard {
        type Item = I::Item;
        effect e = {I::e, P::e};

        fn next(&mut self) -> Option<I::Item> with {I::e, P::e} {
            match self.iter.next() {
                Some(x) => {
                    (self.p)(&x);
                    Some(x)
                },
                None => None,
            }
        }

        // Gives the closure the values of `other`, as the values of `iter`.
        fn chain<J: Iterator<Item = I::Item>>(
            mut self,
            mut other: J,
        ) -> core::iter::Chain<Self, J> {
            loop {
                match other.next() {
                    Some(x) => (self.p)(&x),
                    None => {},
                }
            }
        }
    }
}

fn main() {
    let a: [u8; 8] = [0; 8];
    let it = m::mine(0..8, |x: &usize| {
        let v = a[*x];
        let _ = v;
    });
    let _c = it.chain(100..101);
}
// error: `next` may have the effects `J::e`, but `chain` doesn't say `with J::e`
```

It can't: getting a value from `other` runs `other`'s protocol, `next`,
`next_back` or a method over them, whose effects are `J::e`, and
`chain` doesn't say it may have them, so neither may an impl's. A closure
that runs it has them too, and `chain` is given none. So
`protocol_methods_harmless` takes such a bound as harmless where nothing
`chain` may do names `J`: `Signature::joins` asks that `J` is a type
parameter of the method's own, given whole and otherwise only given back,
bounded by `Iterator`, `DoubleEndedIterator` and markers, in no other
equality and no closure's signature, and named by neither the method's
effects nor an effect bound. Had `chain` said `with J::e`, or `J:
Iterator<e = {}>`, the override above would check, and the walk would
take no adapter's items to be known; with the first, and the rule's test
of effects taken out, the interpreter found it giving the closure `100`.

What a chain gives isn't taken to be what its first iterator gives:
`items_from_protocol` refuses `Chain`'s impl, whose bound says what `B`'s
items are. `for r in (0..3).chain(5..8) { a[r] }` isn't proved of an `a`
of 8, though each value is below 8.

Writing this step found that `Walk::sealed_in_result`, which lets a
closure kept in a sealed adapter be walked knowing what it's given (lemma
S of docs/83), counted on I4′ without asking `protocol_methods_harmless`:
`adapter_roles` asked, and it didn't. With `chain` saying `with J::e`,
which `joins` refuses, the override above, saying it too, was accepted
that way, and gave the closure `100`. Now it asks too. Core as it was
never made the question false, so no program could reach it.

## Why it's sound

- **Q1 (the deque's slots).** Each method keeps the invariant: `push_back`
  writes the slot `at(len)`, past those with values, and `push_front` the
  one before `head`, round the ring, each after making room, so there's a
  free one; `pop_front` reads `at(0)` and moves `head` past it, `pop_back`
  reads `at(len - 1)` and counts it out; growing moves the values that
  went round, slot by slot, to where `at` finds them with the bigger
  buffer. That each slot is in the buffer is proved, of `at`'s result;
  that it holds a value or doesn't is the invariant, which the interpreter
  checks at every `RawBuf` call: reading an empty slot, writing a full one
  or freeing a buffer with a value left stops the test that does it.
- **Q2 (the heap is safe code).** It holds a `List` of pairs and calls its
  safe methods, so every rule of the checker holds of it as of any
  program; the heap's order is what makes it give the least first, and a
  wrong order would give wrong answers, not break a type.
- **J1 (a chained iterator gives a method nothing).** By lemma P1 of
  docs/83, a value of `J::Item` a method has came from a parameter, a
  field, a bound's method, an equality or a closure. `J` is a parameter of
  the method's own, given whole, in no field and no closure's signature;
  its bounds are `Iterator`, `DoubleEndedIterator` and markers, whose
  methods that give an item, or run what does, all have `J::e`, which the
  method's effects don't name, nor does an effect bound say is within
  them; and its only equality is the one that says its items are
  `Self`'s. So every item the method has came from `Self`'s protocol, as
  before, and I4′ holds of `Iterator` with `chain` in it.
- **J2 (a sealed adapter asks I4′).** `sealed_in_result` lets a kept
  closure be walked knowing what it's given only where
  `protocol_methods_harmless` holds, as `adapter_roles` does, so lemma S
  of docs/83 rests on I4′ wherever it's used.
- **J3 (a chain's items are unknown).** `adapter_roles` gives `Chain` no
  role: its impls' bound `B: Iterator<Item = A::Item>` is an equality that
  says what `A`'s items are, which `items_from_protocol` refuses (I3′ of
  docs/83).

## Tests

`tests/t/chain_and_once.t` chains ranges, from both ends, an iterator
that isn't fused, chains in chains and generic ones, and a parser's
lines with an empty one after; `once` from both ends, its length and its
index. `err_soundness_chain_override.t` is the override above, and
`err_soundness_chain_items.t` J3. `tests/t/deque.t` runs 600 pushes and
pops at random ends against a list doing the same, comparing every value
by every way to see them, so it goes round its buffer's end and grows
while it's round, and the interpreter checks each slot it reads and
writes; `tests/t/heap.t` runs 500 pushes and pops of six priorities
against a list, values that aren't `Ord`, and values that aren't
`Discard`, used up by popping or `free_with`.

Each part of `joins` was tried by changing `chain`'s signature in core:
saying `with J::e`, an effect bound `e = {}`, a closure given `&J`, a
`Debug` bound on `J`, and a second equality. With each, the walk stopped
knowing what `(0..8).rev()` gives; with `with J::e` and the rule's test of
effects taken out, the override above gave the closure `100`, and with
`sealed_in_result`'s question taken out, so did the rule as written.

## What it doesn't do

- **A chain isn't bounded.** Of two bounded iterators it could be, while
  their `most()`s add up to no more than a `usize` counts; `chain` would
  have to say so where it's called, or saturate, which a bound's law, that
  each value takes one off, doesn't allow.
- **A chain's items aren't known.** What it gives is what either of its
  iterators gives, which a role of its own, "the items of `A` or of `B`",
  would say, as a disjunction.
- **No `iter_mut` of a deque.** Its values are two slices of one buffer,
  which `RawBuf` lends `&mut` only one at a time; a `RawBuf` method
  lending two parts at once would let it. Nor `insert` or `remove` in the
  middle, `rotate`, `make_contiguous` or `retain`.
- **No changing a priority in a heap,** nor `peek_mut`, `retain` or
  `append`, and values of equal priority come out in no particular order,
  not in the order they went in: a counter in the priority, `(p, n)`,
  orders those.
- **Least first only.** A heap that gives the greatest first is one of
  priorities ordered the other way, which a wrapper type would say, as
  Rust's `Reverse`; core has none.
- **No other sources but `once`:** no `empty`, `repeat` or `from_fn`, each
  once a program needs it.

## Decisions

- **D1 (the owner's): a deque, with two ends,** rather than a queue with
  one way through: a search whose edges cost 0 or 1 puts some at the
  front, and one type serves both. Rust's `VecDeque`.
- **D2 (the owner's): the heap gives the least first,** as shortest paths,
  searches by estimate and schedulers by deadline want, with no wrapper
  type; Rust's `BinaryHeap` gives the greatest.
- **D3 (the owner's): priorities apart from values, `Heap<P: Ord, V>`,**
  rather than values ordered whole, `Heap<T: Ord>`: a value needn't be
  `Ord`, and isn't compared when priorities tie. Its shape is `Map<K,
  V>`'s, `push(p, v)` and `pop()` giving `(p, v)`, as `insert` and
  `pop_first` are; a heap of priorities alone is a `Heap<P, ()>`.
- **D4 (Claude's): `chain` takes an iterator,** as `zip` does, not
  anything `IntoIterator`, whose items T can't name in a bound without a
  second projection: `c.chain(l.iter())`.
- **D5 (Claude's): `chain` asks an iterator for no more once it's said
  `None`,** as Rust's, so it's fused where it switches.
- **D6 (Claude's): t-libs' `heap` goes,** and its users, t-libs' `graph`
  and t-metal's shell, use alloc's: one heap.
- **D7 (Claude's): `once` is `core::iter`'s, not the prelude's,** as Rust's
  is: `use core::iter::once;`.

## Exercises

1. `at(i)` is `head + i` before the buffer's end and `i - room` after it.
   Why can't `head + i` overflow in the first, and why is `i - room` less
   than the capacity in the second? Which refinement of `Deque`'s fields
   does each use?
2. `grow` moves the values in slots `0..wrapped` to `cap..cap + wrapped`.
   Why is there room there, and why does `at` find each value at its new
   slot with the doubled capacity?
3. Write `rotate_left(n)` of a deque with `pop_front` and `push_back`.
   What effect does it have, and when could it say none?
4. Give `chain` a `with J::e`, in your head: write the impl that breaks
   `(0..8).rev()`, and say which part of `joins` refuses it.
5. A heap's `pop` of priorities that tie gives either. Make a search that
   visits states in the order they were found, among those of the same
   estimate, with a `Heap<(u64, u64), State>`.

## Reading

- J. W. J. Williams, "Algorithm 232: Heapsort" (CACM 1964), the binary
  heap; and Robert W. Floyd, "Algorithm 245: Treesort 3" (CACM 1964), which
  makes one of a list in linear time, as `from_list` does.
- The Rust standard library's `VecDeque`, `BinaryHeap`, `Iterator::chain`
  and `iter::once`, whose meanings these follow but for the heap's order
  and its priorities apart from its values.
- Dariusz Biernacki, Maciej Piróg, Piotr Polesiuk and Filip Sieczkowski,
  "Abstracting Algebraic Effects" (POPL 2019): parametricity in effects,
  of which J1 is a small case, code that may not have an effect can't run
  what has it.
