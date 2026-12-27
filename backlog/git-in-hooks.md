[← Backlog](../BACKLOG.md)

# `t` in a git hook can move the user's own `HEAD`

Found by the review of T of 27 Dec 2026, on 0.152.0, and as old as git dependencies (step 27).

Git runs a hook, and what `git rebase --exec` is given, with variables that say which repository
it's in. In a linked worktree (`git worktree add`) they're whole paths: `GIT_DIR` and
`GIT_INDEX_FILE`. `t` fetches a package by running `git` in a directory of its cache
(`src/load/git.rs`), and `git` goes by those variables before the directory it's in. So `init`,
`fetch` and `checkout --detach` all work on the user's repository.

Tried with a `pre-push` hook that runs `t check main.t`, pushing from a linked worktree, with a
package that isn't in the cache yet:

- before: `HEAD` is the branch `wt`, and nothing is changed;
- after: `HEAD` is detached at **the dependency's** commit, and the index holds the dependency's
  files, so `git status` says `lib.t` is deleted and the program's own files are untracked;
- `t` says "can't fetch ..: can't tidy ..: No such file or directory", and nothing of the rest.

`git rebase --exec 't check main.t'` there does the same, and the rebase stops. Nothing is lost, as
the branch still has its commits and the files aren't touched: `git checkout -f wt` puts it back. In a
`pre-commit` hook, where something is staged, git refuses the checkout, and only the fetch is made.
From the main worktree all is well, as the paths there are relative.

Every session of an agent's here works in a linked worktree, and a new pin isn't in the cache. None of
these repos has a hook that runs `t` today.

## Tried

[`git.patch`](git-in-hooks/git.patch): `git` is run without the variables that name a repository. Cargo
does this too. Not `GIT_CONFIG_*` or `GIT_SSH_COMMAND`, by which a login may come. The hook then
passes, and nothing moves. Its test in `tests/git.rs`, `a_hook_s_repository_is_left_alone`, fails
without the fix, and all 21 pass with it.

`tests/git.rs`'s own `git` has the same fault, and it commits: `cargo test` in such a hook would commit
to the branch being pushed. Take the variables out there too, which the patch doesn't.
