[← Backlog](../BACKLOG.md)

# The sizes in t-life's pool, said in its types

Found by the review of t-life, 18 Dec 2026.

The pool keeps its edge rows and the board in `Mutex`es that say nothing of their size. Its code
checks the sizes again where they're read, and quietly does something else where a check fails:

- `get` copies an edge row with `copy`, which copies "what it can": as many cells as the shorter
  of the two has.
- `Pool::board` looks at the size of the board it copies out of its `Mutex`.
- `Band::load` and `Band::store` check `y < board.height()` for each row.
- `exchange` trades nothing when `i >= edges.len()`, and takes no rows from its neighbors when
  theirs are out of `edges`. If that ever happened, the board would be wrong, with nothing said.
- `pool::run` starts no thread for a band `Band::of` can't make, but the barriers still count it,
  so the pool would wait for ever. That can't happen today: `Band::of` fails only where
  `Grid::new` couldn't count the cells.

FRICTION.md's "What's in a `Mutex` is out of sight" says a refined `Mutex` has been possible
since t 0.89.0, "not adopted here yet". It still works on 0.143.0. A copy checked with
`--deny-warnings` and ran a struct `Edges { width: usize, top: Mutex<{ l: List<bool> | l.len()
== width }> }`, made with `List::filled(width, false)`, with `put` and `get` as `copy_from_slice`
of a row `{ r: &[bool] | r.len() == e.width }`.

## What to do

- Each edge row's length, and the board's width and height, in their `Mutex`es' types. Then
  `put` and `get` copy whole rows, `copy` goes, and `Pool::board` gives a `Board` without looking.
- `even` and `odd` known to hold an `Edges` for each band, so `exchange`'s checks go, where the
  checker can prove it.
- The bands made before the barriers, which count how many were made.
- A line in FRICTION.md's entry on how it went, since finding that out is what t-life is for.
