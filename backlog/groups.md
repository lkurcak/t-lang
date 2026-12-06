[← Backlog](../BACKLOG.md)

# Groups to have their effects inferred, by what names mean

`infer::body_groups` puts the bodies in order, callees first, in groups of functions that may
call each other, and judges that from names: every name in a body is a call of every function
so named, a variable's too, and a function's nested in another. So two functions that never
call each other are one group wherever one has a variable named as the other, or as a function
nested in it (retrospective 27).

## What a group still costs its functions

Since 0.132.3 the refinement walk knows a type with a function in it as well in the function's
group as out of it (lemma E1 of `docs/82-item-invariants.md`). What's left:

- A check that waits is made at the group's end, and its error has no note of where the
  effect comes from. With `what_never_runs_changes_nothing` (`tests/golden.rs`) giving its
  variable and its nested function one name, as it did when it found this,
  `err_effect_inferred_chain_note.t` loses "`h` may panic here", and no other program in
  `tests/t` changes. So the test keeps two names.
- An impl of a trait for a function's type, which is found by its effects, fails rather than
  waits ("Deliberately missing" in `docs/24-visibility.md`).
- And a name misses a call: `use self::m::area as circle;` and `circle(n)` is no call of
  `area` to `body_groups`. A caller declared before `area` is then checked before `area`'s
  effects are known, as if in its group: its error, "`circle` may panic, but `caller` doesn't
  say `with panic`", has neither the help nor the notes it has unrenamed (0.132.2).

## Resolving the names

Built, on the branch `fix-groups-by-resolved-names` (c5c8f9e, with its tests, docs and a
changelog entry):

- `infer::calls` says what a body may call, each name as the checker will find it: a plain
  name a variable or a nested function where one's in scope, and else its module's function
  (`Modules::fn_meant`, which marks no import used); a path the function it was resolved to
  (`Modules::paths`); a method every method so named, as its type isn't known before the body
  is typed.
- `Expr::each_scoped` is the one walk that knows which names are in scope where, which a
  closure's captures (`free_vars`) go by too.
- A debug build asserts, once a package's bodies are checked, that each function a body was
  found to name (`Uses::fns`) was in its group or one before it: lemma P1 of
  `docs/119-parallel-bodies.md` needs every call in the order.

Its tests passed, each of T's programs' own too, and their C was the same. It isn't merged,
as with it less is checked at once:

| `t check`, best of 7 | 0.132.2 | names resolved |
|---|---|---|
| t-fmt | 0.90 s | 1.96 s, or 1.48 s with the groups in order of how deep they call |
| t-chess | 0.28 s | 0.29 s |
| `fn main() {}` | 0.16 s | 0.16 s |

By names, 194 of t-fmt's functions are one group, and a group's bodies are all checked at
once, each with the others' effects still to come. Resolved, they're 245 groups, the largest
its parser's 71 expressions, and each waits for those it calls: `parser::exprs::block`'s
group (its slowest body takes 276 ms), then `impl_decl` (220 ms), then `items` (125 ms), one
after another where they were side by side. No order does better than about 1.15 s, as those
three do call each other. On one thread it's 3.5 s either way.

A method's name stays a name with it: t-nonograms' `Board::new` and `Table::new` are one
group, and tcalc's lexer's `self.rest.chars().next()` is a call of its own `next`.

## So, first, one of

- Bodies checked ahead of what they call, with a callee's effects still to come, as in a
  group, and checked again only where that changed what was found: an impl found by effects,
  or an error, for its notes. Then the order costs nothing, and the names can be resolved.
- A group that costs its functions nothing: the note kept through `solve_group`, and an impl
  found by effects waiting as the other checks do. Then how bodies are grouped is only a
  matter of speed: one group for a package would do, and nothing needs the names before the
  bodies are typed.
