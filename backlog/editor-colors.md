[← Backlog](../BACKLOG.md)

# The editors behind T

Found by the review of T of 27 Dec 2026, on 0.152.4.

## Colors

`editors/tree-sitter-t/queries/highlights.scm` says what each word is to Helix and Neovim:

- Its built-in types are the integers and `bool`. `f32` and `f64` (step 101), `char` and `str` are
  colored as a type of the user's.
- `swap` and `replace` are colored as built in, by their names, whoever's they are. They were, before
  there was a core to have them in `core::mem`.
- The `|` of a refinement, `{ n: u8 | n < 9 }`, has no color. It's the only sign or keyword in
  `tests/t` and the libraries that hasn't.

No test asks what color a word gets, but of three things: a nested function's name, a shorthand field
and a doc comment. [The patch](editor-colors/highlights.patch) fixes the three above, with a test that
names them. The grammar's tests pass with it. `t` carries the query, so it goes out with the next
release.

## t-lang.nvim

By reading: there's no Neovim on the runner, so none of this was tried.

- More than half of `lua/t_lang/parser.lua`'s 225 lines get the grammar for a `t` older than 0.24.0
  (23 Oct 2026), which has no `t tree-sitter`: from GitHub, built with the user's C compiler, with a
  file that says which version it was. A `t` that old reads little of today's T. Say "update `t`"
  instead. `:TInstallParser <checkout>` builds one too, and could run that checkout's `t`.
- `ftplugin/t.lua` continues `///` and `//` on Enter, but not `//!`, a module's doc comment since step
  17, after which it writes `//`. `editors/helix/languages.toml` leaves it out too.
