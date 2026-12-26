[← Backlog](../BACKLOG.md)

# t-chess's place in T

Found by the review of t-chess, 21 Dec 2026.

Three repos say three things about t-chess:

- **Its own `CLAUDE.md`**: "Ported once to `t` 0.77.0 as a probe of refined element types ...;
  deliberately **not tracked**: no CI, no pin bumps with t-lang releases. Don't update it for a
  new `t` unless asked." Since the port, eight pull requests have followed T, from 0.78.0 to
  0.140.0 (t-chess#2 to #9). Six dropped a workaround a step had made needless, one marked a gap
  fixed in FRICTION.md, and the last moved the games into `main.run`, which needs 0.140.0.
- **t-lang's `CLAUDE.md`**: each step's pull request times `t check` of t-chess's `main.t`. Each
  retrospective takes the same numbers "each program at its commit pinned to that release",
  and t-chess pins no `t`. The list of T's repos leaves t-chess out, which t-lang's review
  (#263) took to be on purpose. It leaves t-lang.nvim out too, which almanac's `projects.toml`
  has.
- **forge-config's backlog**: "register a runner on the server for each of city, circuits and
  t-chess", and then "an agent gives each its callers (`ci.yml` or `t.yml`, and `pr.yml`) and its
  entry". So t-chess would get a pin and CI. Its `CLAUDE.md` says it deliberately has neither.

And nothing runs t-chess's tests when T changes. A step times its check, which says nothing of
what the game prints. Its 11 games are a transcript written before the port, played compiled
and then interpreted: a test of T's C and of its interpreter. They pass on 0.145.0 in 20 s.
t-chess#10, of its docs and spelling, ran them with 0.147.0.

## What to do

Keep it out of pins and CI, as decided, and say the same thing in each place:

- t-chess's `CLAUDE.md`: no pin and no CI. A step of T's that makes one of FRICTION.md's
  workarounds needless drops the workaround here and marks the entry, as eight have.
- t-lang's `CLAUDE.md`: t-chess among T's repos, unpinned; a step and a retrospective time it at
  its `main`; and a step that times it runs its `tests/run.sh` too. t-lang.nvim in the list.
- forge-config's item without t-chess, saying why, in a pull request there.
