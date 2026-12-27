[← Backlog](../BACKLOG.md)

# `t lsp`'s copies of the libraries, new for each server

Found by the review of T of 27 Dec 2026, on 0.152.4.

An editor needs a file to go to for `List::push`, so each `t lsp` writes core, alloc and std as it
starts, 780 KB in 48 files, to a new directory of the system's temporary one, and leaves them there on
purpose, for links and tabs that are still open (`src/lsp/library.rs`, `docs/analysis.md`). Two things
come of its being a new one each time.

**A library's file goes wrong once the editor restarts.** The next server doesn't know the last one's
copies. So a file of theirs that's opened again, from a saved session or the recent files, is taken for
one of a package of the user's, which is checked, and an error shown in a file nobody has open:

```text
arena.t:71:1: only `core`, `alloc` and `std` can declare an intrinsic: what it does is what the
checker trusts
```

So it did for each of the four library files tried, one of each library and `core/float/dec.t`. The
same goes for one that's open when the server alone restarts, as after an upgrade or a crash.

**They pile up.** Windows seldom clears its temporary directory. `cargo test --test lsp` leaves
73 of them, 56 MB, at each run. The runner's `/tmp` had 6,721, 5.1 GB, all from the morning of 27 Dec.

## What was tried

[The patch](library-copies/copies.patch) puts them in `t`'s cache, beside the packages from git:
`~/.cache/t-lang/sources/<a hash of them>/`, written beside and moved there whole, as a checkout is. A
server whose libraries are there already writes nothing. With no cache it can write in, it does as
today. The README and `docs/analysis.md` say so in it, and `tests/lsp.rs`'s servers have a cache of
their own (the unit tests of `src/lsp.rs` write one copy to that of who runs them).

- A test that a library's file is still one in the next server fails on 0.152.4, with the error above.
- Sixteen servers started at once in one process, a test too, and twenty in processes of their own, left
  one directory, whole.
- A unit test asked for a directory for each server
  (`library_copies_preserve_every_embedded_byte_and_have_separate_identities`), so that no build takes
  another's copies for its own. The hash sees to that, and the test asks for it another way now.
- A directory stays for each `t` whose libraries differ, as each `rev` of a package does.

## `t run`, when it's interrupted

`t run` removes its temporary directory when the program ends, so a Ctrl-C, which ends `t` too, leaves
it with the compiled program in it, 17 KB for the least. So does a closed terminal. In the patch, `t`
removes it as soon as the program has started, which on Unix goes on without its file. A sanitizer's
report still names each function and line with it (gcc's; clang's `llvm-symbolizer` isn't on the
runner, so that one wasn't tried).

`t test` leaves its directory the same way. It starts its program once for each test, so it can't
remove it sooner, and the patch leaves that.

It changes what `t` does, so it's a release.
