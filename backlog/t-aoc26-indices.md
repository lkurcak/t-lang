[← Backlog](../BACKLOG.md)

# Thirty lookups in t-aoc26 that can't fail

Found by the review of t-aoc26, 27 Dec 2026, with t 0.152.4.

Days 9 and 10 keep indices of tiles in lists and structs, as plain `usize`s, and nothing then says
they're in bounds. So each is read by `.get(index)`, 15 times in each day's code, with an error for what
can't happen. If one ever did, from a mistake in the solver, it would blame the input: day 9's Part 2 would
say "traces cannot form a single closed loop", which is also its answer to a board that has none.

`AGENTS.md` asks for every workaround in FRICTION.md. This one isn't there, and day 9 is the one day
with no section at all.

T can say it, and t-maze, t-mnist, t-chess and t-libs do: `List<{ i: usize | i < count }>`.

## The patch

[indices.patch](t-aoc26-indices/indices.patch), for t-aoc26's `main` (db55f2e), has none of the 30
left, and a Day 9 section for FRICTION.md. What it took:

- **Day 9**: the list of tiles to look at, and `neighboring_tiles`' result, say `< count`. `Circuit`
  starts with a `count` that its lists' types name, and holds the paths' ends in a list of their own,
  as a `Tile` in a list can't name `count`. An `Edge` is `{ e: Edge | e.from < self.count && e.to <
  self.count }` where it's a parameter. `connect` and `exclude` say `ensures self.count ==
  old(self.count)`.
- **Day 10's Part 2**: the same, with each tile's four moves and its distance in two lists.
- **Day 10's Part 1**: an edge's reverse was `id ^ 1`, which isn't proved below the number of edges,
  though that's even. Each arc is beside its reverse instead, `arcs[id / 2][id % 2]`.

Applied to a clean copy, every day checks with `--deny-warnings` and all 49 cases pass, and those of
days 9 and 10 in the interpreter too. On 4,000 random boards (day 9, both parts) and 4,000 random
regions for each part of day 10, it gives what the solvers of today give, errors too. The examples take
it as long as they do now.

It's made from the files as they are. If [the CI's item](t-aoc26-ci.md) has run `t fmt` on them
first, apply it to them as they were, then format.
