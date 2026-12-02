# What Advent of Code found

Codex is solving Advent of Code 2026 in T, in lkurcak/t-aoc26 (private),
one directory a day, and logs what got in the way in its `FRICTION.md`.
Day 1, on 0.117.0, found what's below.

The puzzles come out daily through December, and what they find is freshest
while they do, so what they found goes first: step 110, then step 111, then
retrospective 23, which looks at steps 109 to 111 together.

Step 110 (0.118.0) did the first two it found: a variant as the function
that makes it, and `str`'s iterators bounded.

## An ordered map and set in alloc (step 111)

The bundled libraries have `List` and no map, so day 1 counts its IDs in a
`List` it scans for each line. t-libs has a hash map, but Codex kept the
build free of dependencies, and t-lang's docs still name the repo by its old
name, t-hashmap (step 110 pointed docs 27, 28 and 30 at t-libs).

Decided by the owner (2026-12-02): `alloc::map::Map<K: Ord, V>` and
`Set<K>`, B-trees, with `entry(k).or_insert(v)`. Nothing is hashed, so
there's no hash to key and nothing for chosen keys to flood, and they go
through their keys in order, so what a program prints doesn't depend on
the hash. t-libs keeps its hash map.

