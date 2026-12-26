[← Backlog](../BACKLOG.md)

# Checks weaker than they say

Found by the review of 18 Dec 2026. Each of these passes where what it says it checks doesn't
hold.

- **`bench/float/run.py`, nbody and spectral.** `CLAUDE.md`'s Speed section, the script's
  docstring and `docs/105-float-speed.md` all say the script checks that every build gives the
  same answer to the bit. nbody prints its energy with `{:.9}` in T and Rust and `%.9f` in C;
  spectral does the same. That's 9 decimals of about 17 significant digits, so a change to the
  C backend that moves their last eight digits passes. dot, matmul and math print `%.17g` and
  the like. Print all 17 digits, or the bits, in all three languages.
- **An error's fix, in the tests' expectations.** `check_fixes` (`tests/shared/expect.rs`) says
  a fix didn't fix its error only if the same message comes back at the same span. A span is in
  bytes, and most fixes insert text before the error: `mut` on the line above, or a `with ..`
  in the signature. So a fix that leaves its error in place passes, its span moved by what it
  inserted. Compare the span after moving it by the edits before it, or the error's line and
  text. Check that the new test fails with a fix broken on purpose.
- **`tests/extern.rs`.** Its doc says a program must write what its `// prints:` lines say. It
  checks `starts_with`, so anything printed after them passes. A panic needs the prefix, as its
  site line follows. Compare exactly, but for that line after a panic.
- **The docs' `fragment` blocks.** `tests/docs.rs`'s doc, and README's table of fences, say a
  fragment is checked as the body of a `fn main`. It's only parsed and formatted: `check`
  returns `Ok(())` for it. The `// warning:` of the fragment in `docs/02-adts.md` is never
  compared (it holds today). Check them, or say what's done: 16 blocks.
- **The site's build on a pull request.** `pages.yml` says that only changes to what the site is
  built from run it. The library's pages are made by `t doc`, and of its code the list has
  `src/api.rs` and `src/pretty.rs`, but not `src/examples.rs`, which marks the pages' code blocks
  since 0.152.0. A change to it alone is first built with the next change to something on the list.
  Added by the review of 26 Dec 2026.
