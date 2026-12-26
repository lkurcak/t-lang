[← Backlog](../BACKLOG.md)

# t-maze behind T

Found by the review of t-maze, 26 Dec 2026, with t 0.152.0. All of this was tried in one copy: it
checks with `--deny-warnings`, passes `t test`, the transcript interpreted and the terminal, learns
just as `tests/learn.txt` says and as fast, and is about 40 lines shorter.

## Panics that can't happen

Nine, seven of them found on 18 Dec:

- Five "a network for another view": in `agent.t`, `trial.t` and three times in `learn.t`.
- Two "a walk past the last" in `trial.t`, and the `i < walks.len()` where `going` is filled.
- "a maze with no quickest way" in `trial::score`: `walks.iter().zip(quickest.iter())` has no index
  to miss, and then `score` says no `with panic`.
- "another number of walks" in `Learner::new`: `for _ in it: 0..WALKS invariant walks.len() ==
  it.start() && it.start() <= WALKS && it.end() == WALKS`.

## Shapes said twice

FRICTION.md's "A loop forgets what a lend keeps" is why `trial::agent` and `Learner::update`
declare `z`'s rows and columns in its type. Since 0.147.2 or a little before (0.145.0 still needed
it), `let mut z = actor.forward(x);` checks in both, and `trial.t`'s comment and its `m` go. The
entry also says "A `for` can't say an `invariant`", which it could before the agent was written
(`docs/54`).

The entry after it, "400 constraints per case", still holds: with `Learner::go` written out in
`update`, `self.walks.set(i, next)` isn't proved.

## Loops that count by hand

- `play.t`'s `while k <= FRAMES`: `for k in 1..=FRAMES`.
- `main.t`'s `while lesson < lessons`: `for lesson in 1..=lessons`.
- `learn.t`'s `while t > 0 invariant t <= ROLL`: `for t in (0..ROLL).rev()`.
- `trial::score`'s two, the `zip` above and `for r in ratios.iter()`.
- `Game::trail`'s `for i in 0..way.len()`: `for (i, v) in way.iter().copied().enumerate()`.
- `Walk::see`'s zeros: `for v in into.iter_mut()`.
- `main.t`'s `match quickest.first()`: `quickest.first().copied().unwrap_or(0)`.

Two stay `while`s, in `Maze::graph` and `Parts::new`. As `for`s they need the iterator named and
three clauses in the invariant, which reads worse. `(0..n).collect()`, all that `Parts::new` is,
isn't proved to hold `n` values: that goes in FRICTION.md.
