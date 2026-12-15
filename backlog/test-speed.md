[← Backlog](../BACKLOG.md)

# The test suite's speed

A pull request waits for CI's longest job. Of the 15 runs on `main` to aa0bb0c (#242), that was
macOS's in 11, 13.7 to 18.5 minutes, on a runner about three times as slow as the one the other
four had (about 6 minutes, every binary and the build alike: `compiled` 405 s and 135, the build
5.8 minutes and 1.6); in those four it was golden's, Ubuntu's or Windows's, 11.6 to 13.0.
`scripts/ci_times.py` shows the trend, and `scripts/ci_times.py RUN_ID` where one run's time
went.

Before: #224 to #227 waited 15.5 to 19.7 minutes, one round each (retrospective 30), `generated`'s
job 14.7 of the last, as its `math::math_f64_as_mpfr` ran 11 minutes of it, alone for the last
6.3; since then `math` has `generated` to itself and every other family is in `generated_more`.

## Where it went, at aa0bb0c

- macOS, 17.5 minutes: the build 4.9, `compiled` 402 s, `docs` 91, golden 88 (its two tests
  that aren't Linux's alone), the unit tests 62, `lsp` 29, `cli` 25. Every binary in one job,
  one after another.
- golden, 11.3 minutes: 583 s of tests, its seven side by side, each on every core: `golden`
  done at 5.3 minutes, `what_never_runs_changes_nothing` 5.6, `renaming_keeps_meaning` 8.7,
  `node_ids_are_unique` 9.7.
- Ubuntu, 10.2 minutes: the build 2.3, the unit tests 354 s, three of them Linux's alone and
  each on every core (`checking_a_program_leaves_the_libraries_as_they_were`,
  `lowering_what_it_reaches_makes_what_lowering_it_all_makes`,
  `programs_check_the_same_every_way`), `docs` 59.
- `compiled` 5.9, `generated` 6.2, `generated_more` 6.2.

## Done

- `compiled`, timed by phase on four cores here (`taskset -c 0-3`): 219 s, of which the C
  compiler (`-O3`) 41%, the interpreter's run 30%, checking and lowering each program again
  for its C 21%, and starting each compiled program 3%, a `pre_exec` making each start a fork
  of the whole test, its checkers' gigabytes, which stalled its other threads. Each program is
  now checked and lowered once for its run and its C (`run_files_and_build_c`), and started
  through `bash`, which sets the limit of open files the `pre_exec` did: 165 s. On 64 cores the
  fork alone made it 70% longer.
- `docs.rs` ran its 790 blocks one after another: now on every core, 58 s on one core and 16
  on four.
- The build of the tests, all of it the crate itself, as CI's cache has the rest: with lines
  alone for debug information, 105 s on four cores to 79.

## Next

- What these did to CI's jobs, from `scripts/ci_times.py` over a few runs on `main`, as
  macOS's runner varies three-fold.
- The build of the tests, still 3.7 minutes of macOS's job if it went as on four cores here.
- golden's job: split in two, as `generated` was, if Ubuntu's job (the floor, with its unit
  tests) is then the longest where macOS's runner is quick.
- What's left of `compiled`: the C compiler, 55% of it, `-O3` as releases are; checking the
  2,500 programs that don't check, 9%, to know they don't.
- `math_f64_as_mpfr`, the interpreter on the slow paths.
- Then maybe tests split into those for every platform and those for the home server only (a
  forge decision first).
