# Step 111: ordered maps and sets

Code: `alloc/map.t` (`Map`, a B-tree) and `alloc/set.t` (`Set`, a map
whose values are `()`); `List::insert` and `List::remove` in
`alloc/list.t`; and, in the interpreter, `each_measure_call`
(`src/interp.rs`), which measured a postcondition's field of a `&mut`
at the call.

Advent of Code's first day, solved in T by Codex (t-aoc26's
`FRICTION.md`), counted how often each number came up with a list of
pairs, scanned for each one: there was no map in `alloc`, and t-libs'
hash map is a package of its own. T has an ordered one now:

```rust
use alloc::map::Map;
use alloc::string::String;

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut count: Map<String, u32> = Map::new();
    for w in "to be or not to be".split_whitespace() {
        *count.entry(String::from(w)).or_insert(0) += 1;
    }
    out.line(&f"{count:?}")?; // expect: {"be": 2, "not": 1, "or": 1, "to": 2}
    let to = count.get("to");
    out.line(&f"{to:?}") // expect: Some(2)
}
```

A `Map<String, V>` is looked up by a `&str`, as `count.get("to")`, and
any map by a reference to its key type, as `m.get(&3)`: what a key can be
looked up by is a `Probe`, whose `cmp` compares it with a key. A `Set` is
the same tree without values:

```rust
use alloc::set::Set;

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut seen: Set<u32> = Set::new();
    let (a, b) = (seen.insert(3), seen.insert(3));
    out.line(&f"{a} {b} {seen:?}") // expect: true false {3}
}
```

## What says which effects

Looking up, taking out and going through a map in order neither allocate
nor panic, and say so: `get`, `get_mut`, `remove`, `pop_first` and `iter`
have no `with`. Only putting a key in allocates, a node at a time, so
`insert` and `entry(..).or_insert(..)` say `with alloc`. A function that
only takes out says `with {}`:

```rust
use alloc::map::Map;

/// The cheapest item, out of the map.
fn cheapest(prices: &mut Map<u32, u32>) -> Option<(u32, u32)> with {} { prices.pop_first() }

fn main(mut os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut prices: Map<u32, u32> = Map::new();
    prices.insert(5, 50);
    prices.insert(2, 20);
    let c = cheapest(&mut prices);
    os.stdout.line(&f"{c:?}") // expect: Some((2, 20))
}
```

Taking a key out never allocates because no node does after it's made:
each list of pairs is made with room for the most a node holds, and
every `push` onto one is behind a check that it has room. `List::push`
says `with alloc if self.len() == self.capacity()` (docs/91), so where
the checker knows there's room, it knows `push` won't allocate. For
that, `List`'s methods now say that they keep a list's capacity, and
`remove`, new here with `insert`, says it leaves room for one more:

```rust
use alloc::list::List;

/// Moves the value at `i` to the end: never allocates.
fn to_back(l: &mut List<u8>, i: { i: usize | i < l.len() }) with {} {
    let v = l.remove(i);
    l.push(v);
}

fn main(mut os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut l: List<u8> = List::new();
    l.push(1);
    l.push(2);
    to_back(&mut l, 0);
    os.stdout.line(&f"{l:?}") // expect: [2, 1]
}
```

## The tree

A node holds up to `CAP` (11) keys, in order, each with its value and
the child after it, and a child before its first key:

```text
struct Node<K, V> { first: Option<Box<Node<K, V>>>, pairs: List<Pair<K, V>> }
struct Pair<K, V> { key: K, value: V, right: Option<Box<Node<K, V>>> }
```

A node with `n` pairs has `n + 1` children by its shape, so nothing
relates two fields' lengths, and a leaf is a node whose children are all
`None`: splitting, joining and rotating are the same code for leaves and
the nodes above them. Every leaf is as deep as every other, and every
node but the root has at least `MIN` (5) keys, so a map of a million keys
is at most eight nodes deep. `insert` goes down the tree once, splitting
a full child before it goes into it (Cormen et al., ch. 18), and so does
`remove`, giving a child of `MIN` keys one more first, from a sibling or
by joining it with one; a key found above a leaf is swapped for the
greatest key before it or the least after it, taken from whichever side
has more. An iterator keeps the path from the root to where it is, on an
array of 32 places, as no map that fits in memory is deeper, and how many
it has left, which makes it a `BoundedIterator`.

None of it is `unsafe`, and the checker proves every function of it, as
of any library. What T can't state is the tree's shape: that each leaf is
as deep, so that two siblings are both leaves or neither, and that each
node is full enough. The code keeps it; where it counts on it, it checks,
and if the check fails it does something that keeps every key and value
in the map: on a path that the shape rules out, it never drops one,
panics or loops forever, and taking a key out never allocates. A join
whose children aren't both there puts the pair back, a split of a node
that isn't full doesn't happen, and `insert` goes into it as it is, and
a subtree left over is grafted on below the node's last key.
The shape is what makes it fast, not what makes it safe.

## A false alarm in the interpreter

Running the map under the interpreter, which checks every refinement and
postcondition when it can (docs/30), stopped at `join`, whose result says
that it took a pair out of its node:

```text
fn join(x: &mut Node<K, V>, i: ..) -> { r: bool | r == (x.pairs.len() + 1 == old(x.pairs.len())) }
```

The interpreter measures, at the call, what a postcondition names that
won't change by its return; what's behind a `&mut` it measures at the
return. It marked `x.pairs.len()` as behind a `&mut`, but not `x.pairs`
inside it, which it measured at the call: the list as it was then, whose
length is the old one. It measures neither now, at the call. The checker
was right, and the program was too; only the oracle was wrong, about a
postcondition of a field of a field of a `&mut` parameter, so it failed
programs rather than passing wrong ones.

## Why it's sound

- **Lemma M1 (proved as any library).** `map.t` and `set.t` are T, with
  no `unsafe` and no intrinsic: each function is checked by the rules
  every program is, its effects, refinements and loans. That they're in
  `alloc` adds nothing to what the checker trusts.
- **Lemma M2 (the shape isn't relied on for safety).** Every place the
  code would need the shape to be right to stay in bounds, not drop, not
  allocate or not panic, it tests it and has a way out that keeps every
  key and value: what the checker proves is so whether or not the shape
  holds. A wrong shape could only make a map slow, and no code path makes
  one: the generated family checks it after every hundred operations.
- **Lemma M3 (the oracle's fix).** A postcondition's measure of a path
  through a `&mut` is found at return, and so, now, are the paths inside
  it; the rest are measured at the call, as before. So what the
  interpreter checks of an `ensures` is what docs/30 says it means.

The tests are `tests/t/map_*.t`, `set_basics.t`, `list_insert_remove.t`
and `err_map_*.t`; and the generated family `tests/generated/maps.rs`,
which takes `map.t`'s own source as a module of a program, with a checker
of the tree's shape beside it, and runs five sequences of thousands of
operations (random ones over few keys and many, keys in rising and in
falling order, then every other key out and the rest popped from both
ends) in the interpreter and compiled, against Rust's `BTreeMap`.

## What it doesn't do

- **No `iter_mut`**, nor `values_mut`: an iterator that lends `&mut`s
  of a tree keeps a stack of them, each into the one before, which T's
  loans can't say without `unsafe`. `get_mut` and `entry` change one value.
  Since step 135 (docs/135-map-iter-mut.md) a map has both, in safe T: a
  stack of what's left of each node's pairs, not of the nodes, isn't one.
- **No ranges**, `retain`, `append` or `split_off`, and the iterators go
  one way.

Writing it, the checker refused an `if` that picks between two `&mut`
places, a function giving one back, an `ensures` of a node whose keys
are `Ord`, and, it seemed, two `&mut`s one tuple pattern binds: it was
an `||` that read one of them on its right. Each was written another
way, and each is accepted since retrospective 23 (0.119.1), which wrote
them as they were meant.

## Decisions

- **D1 (owner's): ordered, a B-tree, in `alloc`**, beside `List`, rather
  than a hash map there: it needs only `Ord`, its order is what a program
  prints, and its cost doesn't depend on a hash. t-libs keeps its hash
  map.
- **D2 (Claude's): no `unsafe`.** The tree is boxes and lists, and the
  shape it can't state is checked where it's relied on, with a way out
  that loses nothing, rather than trusted in `unsafe` code.
- **D3 (Claude's): a `Probe` trait** to look up by, with impls for `&K`
  and, for a map of `String`s, `&str`, rather than Rust's `Borrow`: a
  probe only needs to compare with a key, and the two impls don't overlap,
  as `str` has no size.
- **D4 (Claude's): `insert` keeps the key that was there**, as Rust's
  does, and needs `K: Discard` to drop the new one.

## Exercises

1. Why must a node hold at least `MIN` keys for `remove` to go down the
   tree once? What would `remove` have to do if a child could have fewer?
2. `CAP` is 11. What goes wrong if it's even, with `MIN` its half?
3. Write `Map::range(lo, hi)`, an iterator of the keys from `lo` up to
   `hi`, from `iter`'s stack. What's its `most`?
4. A `Map<u32, Ticket>`, where `Ticket` isn't `Discard`: which methods
   can't you call, and why does `remove_entry` stay?

## Reading

- R. Bayer and E. McCreight, *Organization and Maintenance of Large
  Ordered Indexes* (1972): B-trees.
- T. Cormen, C. Leiserson, R. Rivest and C. Stein, *Introduction to
  Algorithms*, ch. 18: insertion and deletion in one pass down.
- The Rust standard library's `BTreeMap`, whose API this follows, and
  whose iterators use `unsafe` where this one has no `iter_mut`.
