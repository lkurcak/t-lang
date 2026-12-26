[← Backlog](../BACKLOG.md)

# References to what isn't there

Found by the review of 26 Dec 2026. A soundness argument here is a comment that names a lemma of a
design note, or the function that sees to it: 810 of the first kind. `scripts/site.py` fails for a
Markdown link that goes nowhere, but not for a name in plain text or in a comment, and these go
nowhere:

- **Notes**: `docs/66-raw-buffers.md` (in `docs/112-ffi.md`), `docs/19-io.md` (in
  `docs/26-packages.md`; it's `19-std-io.md`) and `docs/59-lends-past-the-call.md` (in
  `docs/66-one-walk.md`; it's `59-lends.md`).
- **Lemmas and decisions**:
  - F9 of `docs/101-floats.md` (`float_cast`, `src/cgen.rs`), which goes to F7: a cast is F5.
  - D1 and D6 of `docs/67-refinement-aliases.md` (`src/check/refine.rs`,
    `src/check/refine/targs.rs`, `docs/63-what-is-declared.md` and
    `docs/115-places-through-calls.md`), and D1 of `docs/25-type-aliases.md`
    (`src/check/paths.rs`): their decisions have no numbers.
  - M12 of `docs/69-loans.md` (in `docs/70-bounds-in-impls.md`), M2 of docs/21 (in
    `docs/86-trait-contracts.md`) and H7 of docs/17 (in `docs/41-threads.md`).
- **Functions**, in comments:
  - `Checker::settle_closure` (`src/borrowck/build.rs`), `settle_closures` since 0.145.2;
  - `check_universals` (`src/borrowck/regions.rs`);
  - `const_effects` (`src/check/consts.rs`);
  - `check_header_effects` (`src/traits.rs`), which the argument there rests on: that an impl's type
    has no other sets of effects. It holds: `mixed_effects` (`src/check/traits/collect.rs`) refuses
    them, tried on three. But who checks the argument has to find that out.

## To do

Fix these. Then a test, in `tests/docs.rs` or beside it, that every
`docs/NN-….md` named in `src`, `core`, `alloc`, `std` and `docs` is a file, and every "X of docs/NN"
is a label in it, in whichever of the notes' ways of writing one (`**X (…).**` mostly). Of
functions, a name in backticks with `Checker::` or `Walk::` before it is easy to look up; a bare one
is a guess, so leave those out.

That a path to one of a repo's own files, in its docs or comments, is there would hold in any repo:
that part could be a check of forge's.
