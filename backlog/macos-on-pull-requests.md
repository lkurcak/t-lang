[← Backlog](../BACKLOG.md)

# macOS on every pull request?

Since 15 Dec GitHub has had too few macOS arm64 runners. Its notice on each job says "Due to
capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times",
and gives no end date. A job that gets no runner in 15 minutes fails, and passes when re-run.
Of t-lang's last seven pull request runs, five had a macOS job that got no runner on the
first try. #254 waited 22 minutes, 16 of them for macOS; its other jobs took 6.6 at most. On
`main`, no run has passed in full since a53f312 (15 Dec). Linux and Windows jobs start at
once, and with the sanitizers' two runs side by side, about 7 minutes is what the rest of a
pull request waits for.

Of t-lang's 732 CI runs since 1 September, macOS alone failed three, over two problems: step
40's `extern` test, whose C symbol didn't link on macOS (twice on its pull request), and a
`cli` test that a write error fails the command, which exited 0 there (7 Nov, on `main`, at
0.66.0). Windows alone failed 18 runs: five on step 44's pull request, 13 on `main` from 15
to 22 Oct.

## Options

Choose one.

1. **Every pull request, as now.** Each one waits for macOS: while GitHub is short of
   runners, that's 15 minutes more and a re-run. `forge land` could re-run a job that got no
   runner by itself. That would save an agent's turn, but not the wait.
2. **After the merge.** Pull requests test Linux and Windows. Each push to `main`, and the
   weekly run, tests macOS too, and the next push no longer cancels a push's run, as the
   backlog's follow-ups do now. A problem on macOS alone shows on `main` after the merge, and
   if that pull request releases, the release goes out to Homebrew with it.
3. **On the pull requests that release.** A pull request that changes the version in
   `Cargo.toml` (a step's or a fix's) tests macOS; the others don't. Pushes to `main` test it,
   as in 2. No release goes out untested on macOS. A problem from a pull request that doesn't
   release shows on `main`, or holds up the next release until it's fixed. In forge, an input
   to rust-ci (`macos: releases`) that its `changes` job reads.

## Pick

3: of the 14 pull requests from #242 to #255, one released (#242). So most would wait about
7 minutes instead of 7 or 22, depending on GitHub. And Homebrew's users still never get a
version that no macOS ran.
