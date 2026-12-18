[← Backlog](../BACKLOG.md)

# Docs behind the code

Found by the review of 18 Dec 2026, each checked against the code or a run of `t`.

## README

- "Tests": `cargo test --test generated semantics::` runs no test. `semantics` is in
  `generated_more` now, and `generated` has `math` alone. Use `--test generated_more`.
- The lints it lists are 17 of `Lint::ALL`'s 26. It leaves out `non_upper_case_globals`,
  `unused_unsafe`, `missing_safety_comments`, `unwrap_infallible`, `unused_results` and
  `unused_dependencies`. It also leaves out three that are off unless turned on:
  `format_hole_expressions`, `format_hole_effects` and `implicit_panics`.
- T's own keywords leave out `unless`, which is in `lexer::WORDS`.
- The naming rules name only `non_camel_case_types` and `non_snake_case`, and keep all capitals
  "for globals, should T get them". T has `const` and `static`, whose names `naming.rs` wants in
  upper case (`non_upper_case_globals`). That lint's own doc, in `src/error.rs`, says it's for a
  const parameter.
- What the checker takes on trust names a few of core's intrinsics. Core has 77, and the list
  leaves out safe ones, such as:
  - the atomics' operations;
  - `wrapping_mul` and `wrap`;
  - `mul_add` and `fused`;
  - `size_of`;
  - `gpu::ptx`.
- The table of fences leaves out `module`, which `tests/docs.rs` reads and the docs use.
  `fragment`'s row is in `backlog/weak-checks.md`.

## Comments

- `src/borrowck.rs`'s first lines say nothing changes through a `&` but what's in a `Cell`, "by
  its intrinsic `replace`" (docs/37). Since step 46 the primitive is `cell::Unsafe`, by
  `as_mut` and `as_ref`, and `Cell::replace` is T over it (`docs/46-unsafe-cell.md`).
- `fstring_hole` (`src/lexer.rs`) says what follows a hole's `:` "is only `?` yet". `spec`,
  below it, reads fill, side, width, `x`, `0` and places.
- `src/lsp.rs`'s first lines say it reports "the first semantic error". `diagnose` publishes
  them all (`e.all()`), as `docs/analysis.md` says.
- `Val`'s doc, in `src/check/refine.rs`, runs into `Known`'s, which was put between it and `Val`
  (a51379f). So `Known` has both, and `Val` has none.

## The backlog's own

- `backlog/mnist-findings.md`'s first two are there already:
  - `core::panic::panic_with(&f"x = {x} is too big")` panics with a formatted message, and
    allocates nothing (since step 31, before MNIST found it missing);
  - `for x in it: a.iter() invariant ..` checks, and the loop's note suggests an `invariant`.

  What's left is its strings, and t-maze's matrix lent in a `for`.
- "The logic can't bound `2 * i * (2 * i + 1)` from `i < 1000`": it can now. Both
  `if j < 1000 { 2 * j * (2 * j + 1) }` and the product in `for i in 1..1000u32` check `with
  {}`. 0.107.2 refused the `for` form, and step 124's bounded ranges fixed it. So
  `sincos`'s `let i: { i: u32 | i >= 1 && i < 1000 } = if ..` in `core/float/fix.t` can go: a
  change to `fix.t`, so it's checked against MPFR as `CLAUDE.md` says. What's left of the item
  is the message's "known here", which leaves out the loop's bound when `1..129u16` is refused.
