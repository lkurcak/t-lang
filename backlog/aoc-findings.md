# What Advent of Code found

Codex is solving Advent of Code 2026 in T, in lkurcak/t-aoc26 (private),
one directory a day, and logs what got in the way in its `FRICTION.md`.
Day 1, on 0.117.0, found what's below.

The puzzles come out daily through December, and what they find is freshest
while they do, so what they found goes first: step 110, then step 111, then
retrospective 23, which looks at steps 109 to 111 together.

## A variant as the function that makes it (step 110)

`result.map_err(SolveError::Io)` says "`SolveError::Io` has 1 field but 0
were supplied", so each error turned into the program's own before a `?` is
a closure, `map_err(|error| SolveError::Io(error))`, and so is
`.map(|x| Some(x))`. A function's name is already a value of its `fn` type
(docs/78-callable-values.md).

Decided by the owner (2026-12-02): `E::V`, a variant with fields written
without them, is a `fn(T1, .., Tn) -> E`, as a named function's value is,
so two of them join in an `if`. Where a field has a refinement it's refused,
and the message offers the closure, as a function with a refined parameter
is refused today ("a call through a value wouldn't check").

## `str`'s iterators bounded (step 110)

`for (i, line) in s.lines().enumerate()` says "`next` may panic", as
`Lines` isn't a `BoundedIterator`, so `enumerate`'s count could overflow
for all the checker knows. Each line it gives takes at least a byte off
what's left, so its `most` is the bytes left; `chars` and `split_whitespace`
the same, and `split` one more, for the piece after the last separator. A
puzzle's grid is read with `lines().enumerate()` and `chars().enumerate()`.

## An ordered map and set in alloc (step 111)

The bundled libraries have `List` and no map, so day 1 counts its IDs in a
`List` it scans for each line. t-libs has a hash map, but codex kept the
build free of dependencies, and t-lang's docs still name the repo by its old
name, t-hashmap (docs/27, 28 and 30; step 110 points them at t-libs).

Decided by the owner (2026-12-02): `alloc::map::Map<K: Ord, V>` and
`Set<K>`, B-trees, with `entry(k).or_insert(v)`. Nothing is hashed, so
there's no hash to key and nothing for chosen keys to flood, and they go
through their keys in order, so what a program prints doesn't depend on
the hash. t-libs keeps its hash map.

