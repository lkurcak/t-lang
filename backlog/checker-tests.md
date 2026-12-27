[← Backlog](../BACKLOG.md)

# What the checker's tests don't reach

Found by the review of T of 27 Dec 2026, on 0.152.0. The checker, the borrow checker and what they
rest on were built with 16,599 breakages in them, one spot each: a condition always true or false, a
`<` for a `<=`, an arm or a statement gone. Each is behind a number that's picked as `t` starts, so
one build does for all.

- 15,049 are reached by some test, where a breakage counts as reached if it would change an answer.
- 1,550 are reached by none, of golden, the families and all the rest. Most are guards that can't
  matter, or messages. 119 are whole statements that never run. `check/refine/sources.rs` has the
  greatest share, 69 of its 264, and `check/refine/summary.rs` 32 of 131.
- Reading those 119 is what found [the walks that forget arrays](forgotten-kinds.md): one was the
  path of a type that holds itself through two impls.

Then 28,998 programs, those of `tests/t` with a word or a line changed, were given to some 5,800
breakages, those that 60 programs of `tests/t` hadn't noticed. 60 took a wrong program for a right
one. All of `tests/t` catches 55 of them, and [`tests.patch`](checker-tests/tests.patch) has a
program for four of the other five, and one for a statement that nothing ran:

| what can break unseen | test |
|---|---|
| what a drop at a `return` may write (`mir_drop`, `check/refine/mir.rs`) | `err_soundness_drop_at_return.t` |
| any undeclared lifetime is fine beside a declared one (`Lifetimes::region`) | `err_lifetime_undeclared_beside_one.t` |
| dividing by 0 in the logic (`Walk::divide`) | `err_soundness_pred_div_by_zero.t` |
| `Box::made(6)` is `Box::new(6)` (`box_new`, `check/paths.rs`) | `err_box_no_such_function.t` |
| what a closure needs to outlive `'static` (`closures_in`, `borrowck.rs`) | `err_soundness_closure_param_static.t` |

The fifth is in `post_now` (`check/refine.rs`): what's behind a call-scoped `&mut`, with no place
known, is taken for what it was before the call. No small program that shows it was found:
`index_mut_receiver.t` with `let shared = &mut l;` in line 24 does. The rules are right today.

## Dead code

[`dead.patch`](checker-tests/dead.patch), 84 lines fewer, takes out three things that no program can
reach. Each was first made a panic, which nothing in the tests or in 3,465 other programs met:

- an assignment of a call's result over an old value (`Elaborator::statement`,
  `src/borrowck/drops.rs`), with its temporaries: the result is always in a temporary by then;
- a loop back to a body's first block (`initialise_flags` and `retarget`, there): `loop` starts one;
- a `let` with a refinement and no value (`mir_dead`, and `Walk::unset`): `let_refinement` refuses it.

A `debug_assert!` stands for each of the first two, and every test passes with those on.
`exhaust::variant_inhabited`, which it found too, is in [what nothing reads](unread-code.md).