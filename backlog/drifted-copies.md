[← Backlog](../BACKLOG.md)

# Copies that have drifted

Found by the review of 18 Dec 2026: the same decision is written in more than one place, and the
copies already disagree.

## The built-in effects

The built-in effects' names are written out in seven places:

- `resolve_effects` in `src/check/generics.rs` has all four: `panic`, `alloc`, `unsafe` and `global`;
- two identical `atom_of` closures, in `src/check/traits/collect.rs` and `src/check/refine.rs`;
- two more places in `src/check/refine.rs`, near its end;
- `declare` in `src/check/generics.rs`;
- `src/rename.rs`.

The last two check only `["panic", "alloc"]`. They date from step 17, and `global` came in
step 38.

So `effect global` is taken as an effect parameter's name, and every `with global` after it
means the built-in effect:

```rust,unformatted
fn apply<effect global, F: Fn() -> i64 with global + Discard>(f: F) -> i64 with global {
    f()
}
// apply(|| panic("x")): "this closure may panic, but `apply` needs calls of it to fit
// `fn() -> i64 with global`, which can't panic"
```

The same program with the parameter named `e` checks. `effect alloc` is refused: "`alloc` is a
built-in effect, so it can't be an effect parameter's name". `effect unsafe` is refused as a
keyword. Rename has the same list of two, so it probably renames a parameter to `global`; try
it.

One function from a name to the built-in effect, used in all seven places, fixes both. Add a
test of `effect global`'s error, and one that a rename to it is refused.

## A `t.toml`'s `programs`

Two parsers read `programs`. `load::listed_programs` reads it for the walk of a directory
(`programs_under`). `Loader::manifest` reads it again with the rest of the file. Only `manifest`
refuses a name listed twice, so the walk lists it twice:

- With `programs = ["a.t", "a.t"]`, `t check .` says "`a.t` is already in `programs`" twice.
  `t test .` says "all 2 programs: 0 passed; 0 failed", then "failed: a.t, a.t".
- A `t.toml` that isn't TOML is reported twice, in two shapes: "error: `t.toml`: it isn't TOML:
  unclosed array, expected `]`", then a syntax error with its span.

One reading of `programs`, shared by both, and a walk that leaves to the loader the errors it
would report anyway. `manifest` is about 300 lines with four keys' parsers inline, and one
function for each key makes it easy to share.
