[← Backlog](../BACKLOG.md)

# One `verdict` for the generated families

Found by the review of 26 Dec 2026. Each family in `tests/generated/` checks a program and runs it
with the oracle on, by a `verdict` of its own: 35 of them in 34 files, in 15 versions, some 800
lines, with `enum Verdict` 20 times. `tests/shared/` has only `cores.rs` and `kept.rs`. A new
family starts as a copy of the last, and the copies have come to differ in what they let by:

- **A program that doesn't parse.** Those that give a `Result` (`entry`, `inherit`, `joins`, `laws`,
  `learned`) assert that a refusal is `Phase::Type`. Those that give a `Verdict` (`bounds`,
  `captures`, `loans`, `origins`, `soundness`, `sources` and others) don't, so a lying program with
  a typo in it counts as refused.
- **A run that fails.** The second kind drops what `interp::run` gives, `let _ =`, so a program that
  stops with a runtime error counts as `Ran`. The first kind says "accepted, but it failed".
- **Any reason will do.** `bounds`, `captures`, `lent_whole`, `origins` and `sources` take a
  refusal for any reason. `soundness` does too, but has a test beside it that each program is
  refused for its refinement (`each_program_is_about_the_refinement`), and says why.

The review logged why every program in 17 families is refused, 2,247 refusals. All but one are
type errors that are about what the family tests, so nothing is hidden today, but for this:

- `kept_poker_field` in `sources.rs` is there to see that a function kept in a field can't hand 100
  to a closure that takes less than 8. It's refused for its field's type, "expected `fn(&mut Each<I,
  F>) -> ()`, found `fn(&mut Each<I, F>) -> () with F::e`", so it never gets that far, on 0.139.4
  either. A field can't say `with F::e`. With `F: FnMut(usize) with {}` on `poker`, it's refused for
  `r < 8`, as it should be.

## To do

One `tests/shared/verdict.rs`, that gives `Ran`, `Failed` (a runtime error), `Refused` (the error,
whole) or `Broke`, and panics at a syntax error. Each family then says what it expects of `Refused`:
the start of the message at least. Then see that each family still fails with its rule taken out, as
its header says, as that's what the copies were tried with.
