# Step 135: a map's values changed in place

Code: `Map::iter_mut` and `Map::values_mut`, `IterMut`, `ValuesMut`, and
`IntoIterator for &mut Map` in `alloc/map.t`.

Advent of Code's seventh day divided every coefficient of an equation, a
`Map<&str, i64>`, by their common factor. `for (_, value) in &mut map`
was refused, as `&mut Map` wasn't iterable, and `map.iter_mut()` wasn't
there, so it built a second map of the quotients. Now:

```rust
use alloc::map::Map;

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut terms: Map<&str, i64> = Map::new();
    terms.insert("x", 6);
    terms.insert("y", -9);
    for v in terms.values_mut() {
        *v = *v / 3;
    }
    out.line(&f"{terms:?}")?; // expect: {"x": 2, "y": -3}
    for (k, v) in &mut terms {
        if *k == "x" {
            *v = 10;
        }
    }
    out.line(&f"{terms:?}")?; // expect: {"x": 10, "y": -3}
    Ok(())
}
```

- **`m.iter_mut()`** gives each key, by reference, with its value, to
  change, in the keys' order, and **`for (k, v) in &mut m`** does the
  same.
- **`m.values_mut()`** gives each value, to change, in its key's order.

A key can't be changed: it says where its value is in the tree.

## How it goes through the tree

A map is a B-tree of nodes, each a list of pairs, a key with its value
and the child after it, and the child before its first pair
(docs/111-maps.md). `iter` keeps the path from the root to where it is,
each node by reference with the index of its next pair. `iter_mut` can't:
two `&mut`s of a node and of a child under it would both reach the
child.

So `iter_mut` keeps, for each node on the path, what's left of its pairs:
a slice's `IterMut` over them, which lends each pair once and keeps no
way to it after (`core/slice.t`). Going down from a node, it splits it
into its pairs, which it keeps, and its first child, which it goes into,
to the first leaf. To give the next value it takes the next pair from the
last it keeps and splits that into its key, its value and its child: the
key and the value it gives, and it goes down the child. So no part of
what it keeps reaches what another part does, or what it gave: it's safe
T, and the borrow checker proves so, as of any program.

Writing the map, step 111 said an iterator that lends `&mut`s needed
`unsafe`, as a stack of them each into the one before. That was a stack
of nodes; a stack of what's left of each node's pairs isn't one.

## What's known after

Each says it gives as many as the map has keys, at most, so `enumerate`
of it can't panic, and that the map has as many after:

```rust
use alloc::map::Map;

fn number(m: &mut Map<u32, usize>) -> { r: usize | r == old(m.len()) } with {} {
    for (i, (_, v)) in m.iter_mut().enumerate() {
        *v = i;
    }
    m.len()
}
```

That the length stays is step 109's rule: what `iter_mut` gives can write
values of `Pair<K, V>`, in places of that type, and `len()` reads the
map's own count, which isn't one and isn't in one.

## Why it's sound

- **Lemma I1 (proved as any library).** `IterMut`, `ValuesMut` and the
  methods are safe T, with no `unsafe` and no intrinsic, checked by the
  rules every program is: no two of the `&mut`s it gives reach one value,
  and none outlives the map, as the borrow checker proves of its body;
  and while one lives, the map is lent, so nothing else can use it, as
  with any `&mut` a call's result holds.
- **Lemma I2 (the count it keeps).** It gives at most `left` values, the
  map's `len` when it was made, one fewer each time: what its
  `BoundedIterator` impl says, proved of its body. If the tree's shape
  were wrong, it would give fewer values than the map has, never one
  twice, as each pair is lent once.

## Tests

`tests/t/map_iter_mut.t` changes every value of a map of 3,000 keys, a
tree several nodes deep, by `&mut m`, and checks each was changed once,
in order; then `values_mut` after taking two keys in three out; t-aoc26's
division; `number` above, and the length kept by `values_mut` and by
`&mut *m`, in functions that say `with {}`; and a map of tickets that
must be handed in. `err_map_iter_mut_insert` and
`err_map_values_mut_outlives` are a map changed while a value it lent
lives, and a value that outlives its map. The generated family
`tests/generated/maps.rs` changes each value in place every 500
operations and after taking keys out, by `&mut m` and by `values_mut`,
against Rust's `BTreeMap`, in the interpreter and compiled. Without
going down to each pair's child, the first and the family fail; without
what `values_mut` or `&mut m` ensures, or the `BoundedIterator` impl, the
first is refused.

## What it doesn't do

- **The rest of `Map`'s:** ranges, `retain`, `append`, `split_off`, and
  iterators from the back, as `next_back`; each once a program needs it.
- **`Set` has no `iter_mut`,** as Rust's hasn't: its keys can't change.

## Decisions

- **D1 (Claude's): what's left of each node's pairs, not a stack of
  nodes.** It needs no `unsafe`, so step 111's D2 holds; it's as deep a
  stack of 32 as `iter`'s, made by `core::array::from_fn`, as a slice's
  `IterMut` isn't `Copy` and `[None; 32]` would copy it.
- **D2 (Claude's): `iter_mut` and `values_mut`, as Rust's,** and `&mut m`
  in a `for`; no `keys_mut`, as Rust has none.

## Exercises

1. `iter`'s stack holds a node and an index. Why can't `iter_mut`'s?
2. Write `retain(&mut self, f)`, which takes out each key whose value `f`
   says no to, from `iter_mut` and `remove`. Why can't it take them out
   while it goes?
3. An iterator from both ends, as Rust's: what would it keep for its
   back, and how would it know where the two meet?

## Reading

- The Rust standard library's `BTreeMap::iter_mut` and `values_mut`,
  whose meanings these follow.
- docs/111-maps.md, the map, and docs/109-what-a-lend-keeps.md, what a
  `&mut` lent past a call keeps.
