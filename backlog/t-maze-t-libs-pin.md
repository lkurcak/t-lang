[← Backlog](../BACKLOG.md)

# t-maze's t-libs, 35 commits behind

Found by the review of t-maze, 18 Dec 2026.

`t.toml` pins t-libs at `4d9e9c3` (t-libs#135, 6 Dec). Of the 18 commits since, one changes a
package t-maze uses: t-libs#144, the graph's Dijkstra on alloc's heap and `shortest_path` on
alloc's deque, with t-libs' own `heap` gone. t-maze is the graph's one dependent, and it still
tests the graph from before that change.

Tried in a copy, on t-libs' main (`f782a1d`) with t 0.143.0: `t check --deny-warnings` passes,
the agent learns just as `tests/learn.txt` says, and one case of `main.run` changes. `maze 20 8
5`'s quickest way is drawn as another just as quick, still 34 steps taking 61. Bump the `rev`,
check that the new way takes the same, and bless it (`BLESS=1 tests/run.sh`).

Every T repo's pin drifts, as `forge bump` moves only `t-version`: tcalc's is 119 commits
behind, t-nonograms' 113, t-life's 94, t-mnist's 18. That's a forge check, or a bump of
`t.toml`'s t-libs `rev` beside `t`'s.

## Since: found by the review of 26 Dec 2026

It's 35 commits behind now. In the packages t-maze uses, they change only the examples in doc
comments (t-libs#170), beside t-libs#144. On t-libs' `9e20e3c` with t 0.152.0 it's as it was: it
checks, the agent learns the same, and `maze 20 8 5`'s quickest way is drawn as another of 34
steps, still taking 61.

t-mnist's pin is the same `4d9e9c3`. On `9e20e3c` with t 0.152.0 it checks, and `linear`, `mlp` and
`cnn` give the same bits.
