[← Backlog](../BACKLOG.md)

# t-maze's agent, never run in the interpreter

Found by the review of t-maze, 18 Dec 2026.

Three places say `t test` runs a lesson of the agent in the interpreter, which checks as it goes
what the checker proved:

- `learn.t`'s test `a_lesson`: "A lesson in the interpreter, which checks as it goes what the
  checker proved".
- `tests/run.sh`: the agent's learning isn't in the transcript, which the interpreter runs too,
  as "it would take minutes for its trials (`t test` runs a lesson there)".
- FRICTION.md, the agent's "What worked": "`t test` runs a whole lesson in the interpreter, which
  checks what the checker proved, in about a second".

`t test` has compiled the tests since step 44 (5 Nov), and only `--interp` interprets them
(`docs/31-tests.md`). The agent came on 3 Dec, so this was never true. CI's one interpreted run
is `t test --interp main.t main.run`, the transcript, which never reaches the agent. So no line
of `agent.t`, `learn.t` or `trial.t` has run in the interpreter in CI, and only the proofs check
their indices. The compiled C trusts them.

On 0.143.0, `t test main.t a_lesson` takes 5 s, the build included. `t test --interp main.t
a_lesson` was still running after 16 minutes, and was stopped there. Each module's other tests
take 3 to 7 s interpreted, the check included (`agent::`, `maze::`, `search::`, `trial::`).

- Run the unit tests in the interpreter too, all but the lesson. A filter is a substring, so
  that's one run per module, about 20 s. A lesson small enough to interpret, if one can be made
  without changing what `tests/learn.txt` says, would cover `learn.t`.
- Then say in all three places where the lesson runs.

## Since: found by the review of 26 Dec 2026

On 0.152.0 the lesson still hadn't ended after 15 minutes interpreted. The other tests take 4 to 5 s
a module, nearly all of it the check, so the four can run at once.

A small lesson can be interpreted. Nearly all of the time is the networks' products, so what counts
most is how wide the hidden layers are. `a_lesson`, with the constants changed in a copy, the check
included:

| `WALKS` | `ROLL` | `HIDDEN` | Time |
| --- | --- | --- | --- |
| 2 | 2 | 8 | 4.6 s |
| 4 | 16 | 8 | 7.8 s |
| 16 | 32 | 8 | 37 s |
| 2 | 4 | 128 | 47 s |

So if `agent::net` is told how wide, and a `Learner` how many walks and steps, by parameters that
`maze learn` and the game give as today, a test of 4 walks of 16 steps on layers of 8 runs all of
`Learner::update` in the interpreter in a few seconds, and `tests/learn.txt` stays as it is.
