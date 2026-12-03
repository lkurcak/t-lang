# What the maze agent found

Writing t-maze's agent, which learns to walk mazes by A2C on t-libs' `nn`
(0.119.1, 2026-12-03), found no checker bugs, and the gaps below. The
evidence is in t-maze's `FRICTION.md` ("The agent") and t-libs' ("For
reinforcement learning").

## `unused_imports` doesn't see refinements

`use nn::Layer;` is needed for `{ n: Net | n.inputs() == FEATURES }`, a
trait's measures in a refinement ("`inputs` isn't a measure" without it),
and then the lint says it's unused. An `#[allow(..)]` can't go on a `use`,
so two of t-maze's modules allow unused imports throughout. The lint
should count a name used in a refinement, and `#[allow]` could go on a
`use`.

## 400 constraints per case

In a method of a struct whose fields hold mazes (each a grid with
invariants), `let walk = &mut self.walks[i];` in a loop brought everything
known of a walk's maze into every proof after it, and an index of a list
of 512, `ended[r]`, wasn't proved: "the proof exceeded the solver's limit
of 400 constraints per case". Moving the step into a method of its own
proved both. Facts about a value no later expression mentions could be
left out of a case.

## Smaller ones

- No sort in core, alloc or std: the median of 100 floats is an insertion
  sort. A `sort` of slices of `Ord`, and `sort_by` for floats by
  `total_cmp`.
- `saturating_mul` beside `saturating_add` in `core::num`.
- An array literal of refined values, `[right(d), d, ..]`, each `{ d:
  usize | d < 4 }`, is a `[usize; 4]` unless its type is written.
- `for _ in 0..50 { .. }` says "cannot infer `T` for this use of
  `core::ops::Range`" when the variable isn't used: an integer literal's
  default type, `i32`'s in Rust, or `usize` here, where nothing else
  says.
