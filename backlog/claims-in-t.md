[← Backlog](../BACKLOG.md)

# T's claims, proved in T

The owner decided on 22 Dec 2026 that T learns to say and prove a program's claims itself, and that
Lean is for what's left (`CLAUDE.md`, Decisions). It's the way of Dafny and Verus, and of Liquid
Haskell, which did it to a language that was there already: a claim calls the language's own
functions, those that change nothing and end, and a proof is such a function too. Vazou et al.,
*Refinement Reflection (or, how to turn your favorite language into a proof assistant using SMT)*
(arXiv 1610.04641; POPL 2018, 1711.03842), is the one to read first.

It takes four things. The first is there: a function that says it `ends` is checked to
(`docs/138-ends.md`). The second is an item of its own under Later, a call made for what it proves
and not run. These are the others.

## What there is, on 0.145.0

- A proof by induction is a function: `gauss`, of `2 * s == n * (n + 1)`, checks, and a call of it
  gives another function the fact.
- "For every" is a function's parameters: `mul_mono` of any `a <= b` and `c` under 1,000 gives
  `a * c <= b * c`, and checks. What can't be said is a "for every" that's assumed, as "`a` is
  sorted" is of a parameter.
- `a[0] <= a[1]` in a refinement: "a refinement can only call a measure of a name, or of a field of
  one".
- `double(n) > 4`, a function of the program's: "a refinement can only use literals, names, fields,
  .. measures, ..".
- A recursive measure of an enum: "a measure's `match` can only say which variant a value is".

## Claims that call T's functions

A function that has no effects and says it `ends`, called in a refinement:

```text
fn sorted(a: &[i64], n: usize) -> bool { n < 2 || a[n - 2] <= a[n - 1] && sorted(a, n - 1) }
```

The checker knows that it gives the same for the same arguments, and opens its body once where a
proof asks. Opening it by itself, as far as it helps, is where checking gets slow and its time
hard to foretell: so asked for first, and timed as `CLAUDE.md` says before any of it is automatic.
A function that doesn't end can't be let in: its body, taken as an equation, may prove anything.
"The same values, in another order" is a function too, how often `x` is in `a`, equal for every `x`.

## What's in an array

The checker knows an array's length, and of its values only what their type says of every one. It
needs `a[i]` as a value of the logic, and what a write does: after `a[i] = v`, `a[i]` is `v`, and
`a[j]` of another `j` is as it was. `swap`'s `ensures` would say that of its two places and the
rest, where a list's says only that its length and capacity stay. Each read after a write is a
case, whether `i == j`, and the solver stops at 512, so this is the big one of the four.

## Done when

[lean-claims/sort.t](lean-claims/sort.t), the insertion sort that Lean proves in 46 lines beside it,
says in its signature that it sorts and keeps its values, and T checks it. The five broken sorts of
[lean-claims.md](lean-claims.md) are refused.

What it costs: the checker is all trusted, about 24,000 lines of `src/check/refine*` today, and this
adds to it, where a Lean proof is checked again by others' checkers. Each rule here gets its
generated family first, honest and lying (`CLAUDE.md`, Testing a new rule).
