[← Backlog](../BACKLOG.md)

# `t`'s temporary directories, on a machine that's shared

Found by the review of T of 27 Dec 2026, on 0.152.0.

`t run`, `t build` and `t test` write their C and the program they run in directories of `/tmp`
named by their process, `t-lang-build-4711-0` and `t-lang-run-4711-0`, and make them with
`create_dir_all`, which takes one that's there already. `scratch_dir` (`src/lib.rs`) drops the error
too, if it can't. So on a Linux machine with other users, any of them can make the directories of the
next process numbers beforehand, and then:

- a link in one, `main.c`, has `t` write its C over what the link names, any file of whoever runs `t`.
  Tried, with 6,000 such directories in a `TMPDIR` of its own: `t run p.t` ended with 0, and
  the file was the program's C. Linux's `protected_symlinks`, on there, is about links in `/tmp`
  itself, and doesn't stop one a directory down;
- the program compiled into one of theirs is theirs to replace before `t` starts it. Not tried.

It's nothing on a machine of one user, or on macOS, whose temporary directory is each user's own.

`t lsp` makes its own right (`LibrarySources::new`, `src/lsp/library.rs`): one that wasn't there, for
its user alone, "as the system temporary directory can be shared by other users". The same few lines
are there four times: in `scratch_dir`, twice in `src/cgen.rs`, and in `t lsp`'s.

## Tried

[`scratch.patch`](temp-directories/scratch.patch), 5 lines fewer: `scratch_dir` makes a new
one, mode 0700, or goes on to the next number, and `src/cgen.rs` calls it. With the 6,000 directories
there, the program ran and the file was as it had been. `tests/cli.rs` passes. A `TMPDIR` that isn't
there is an error now, where `t` made it: "cannot write `/nope/t-lang-build-4711-1/main.c`".

Then have `t lsp` call it too, and a test: a `TMPDIR` that has `t-lang-build-N-0` for the next few
thousand `N`, each with the link, and the file it names unchanged.
