[← Backlog](../BACKLOG.md)

# What nothing reads

Found by the review of 18 Dec 2026. `lib.rs` declares most modules `pub`, so rustc can't warn
about a `pub` item that nothing uses. Every repo of forge's with a library beside its binary has
the same blind spot, so a check that finds `pub` items nothing in the workspace uses may be
worth one of forge's.

## Five of `Info`'s maps

`Info`'s `literals`, `coercions`, `methods`, `captures` and `calls` (`src/check/info.rs`), with
`Resolved`, which only `methods` holds, have not been read since step 32 (d75ad9c). That step
took out the last readers, `self.info.methods[&name.id]` and `self.info.coercions.get(..)`.
The borrow checker reads `Typed`'s own `coerced`, `methods`, `calls` and `captures` instead.
Their doc comments still say they're "for `lift`", and "the MIR writes them out".

They aren't free. Nine places in the checker write them. `parallel.rs` takes each in from the
threads, puts it aside and back (`Outputs`), and compares it in
`programs_check_the_same_every_way`. And each thread's checker copies them (see "Less memory
checking at once", under Later).

To find them, `rg -n "info\.(literals|coercions|methods|captures|calls)\b" src` shows only
`insert`s.

## Smaller ones

- `exhaust::variant_inhabited` has had no caller since step 122 (d54562e). Its doc says the
  match check and the refinement walk are decided by "the same function" (lemma C4 of
  `docs/90-conditional-effects.md`). The walk calls `variants_inhabited`, which does the variant
  case of `inhabited_ctor_in` again rather than calling it. A rule added there, as arrays' was,
  doesn't reach the walk. Delete the first, and have the second call `inhabited_ctor_in`, with
  C4's doc on it.
- `Vis::is_public` (`src/ast.rs`) has never been called. `Type::may_borrow` (`src/types.rs`)
  hasn't been since step 6c, `Warning::render_all` (`src/error.rs`) since step 6d.1, and
  `Executable::into_program` (`src/mono.rs`) since step 32. Each search finds only the
  definition.
- `LawDef::conditional` (`src/traits.rs`) is set and never read.
