[← Backlog](../BACKLOG.md)

# t-aoc26's CI, a copy of forge's

Found by the reviews of t-aoc26, 18 and 26 Dec 2026, checked with t 0.152.0.

t-aoc26 joined forge's manifest on 24 Dec (forge-config#92), with its own `ci.yml` listed as one no
shared workflow covers. But that file is `t-ci.yml` written again, and less of it:

- **It checks less.** It runs `t test` alone. Every other T program's `tests/run.sh` runs `t check
  --deny-warnings` and `t fmt --check` too. 11 of t-aoc26's 18 `.t` files aren't as `t fmt` writes
  them: 155 lines that it makes 341. In a formatted copy, `t check --deny-warnings .` passes in 2 s,
  and all 49 cases pass with `t test --deny-warnings`.
- **Its pin is moved by hand**: 13 pull requests from 19 to 25 Dec. `forge bump` reads a pin from a
  `t.yml` alone, and t-aoc26 keeps its in `ci.yml`'s `env`.
- **It has no time limit**, so a solver that never ends holds its runner for GitHub's six hours.
  `t-ci.yml`'s is 30 minutes. Its `actions/checkout` is a major version behind `t-ci.yml`'s.

## What to do

In this order, as `forge bump` reads the `t.yml` of every repo it manages:

1. **forge**: `pins::bump` always turns on auto-merge. t-aoc26 is private, the one private repo with
   a pin, so forge gives it no ruleset, nothing requires its check, and `gh pr merge --auto` merges
   at once, before the check has run (`CLAUDE.md` here says so). For a private repo, open the pull
   request and leave the merge to `forge land`, and print that.
2. **t-aoc26**: `tests/run.sh` with no case list runs `t check --deny-warnings .`, `t fmt --check
   day-*/*.t` and `t test --deny-warnings`; the 11 files formatted; and a `t.yml` that calls
   `t-ci.yml`, as t-grep's does, in place of `ci.yml`. With it:
   - `AGENTS.md`'s "Acceptance" names `ci.yml` and its `examples` job, which become `t.yml` and
     `ci / ok`. It never says where what's next is kept: in this repo's `BACKLOG.md`, as t-grep's
     `CLAUDE.md` says.
   - FRICTION.md's "Installing a pinned T compiler in CI" says moving the digest is by hand. It's
     settled.
3. **forge-config**: `[repos.t-aoc26]` takes the tag `t`, and its `own_workflows` goes.
4. **Here**: `CLAUDE.md` says t-aoc26 is "not managed by forge: its pin is in its `ci.yml`", and, of
   a step's pin bumps, "t-aoc26's is by hand".
