[← Backlog](../BACKLOG.md)

# The test suite's speed

A pull request waits for CI's longest job. Of the 15 runs on `main` to aa0bb0c (#242), that was
macOS's in 11, 13.7 to 18.5 minutes, on a runner about three times as slow as the one the other
four had (about 6 minutes, every binary and the build alike: `compiled` 405 s and 135, the build
5.8 minutes and 1.6); in those four it was golden's, Ubuntu's or Windows's, 11.6 to 13.0.
Since #246, macOS's `compiled` has a job of its own, since #248 the unit tests that go through
every program have two, since #249 the interpreter's checks copy less, since #252 golden and
the docs' programs run on Linux alone and a third of `generated_more` runs in Ubuntu's test job,
and since #254 checking any program copies and goes through less of the libraries,
`fn main() {}` 27 ms where it was 50, and since forge#66 what the C compiler made of each
program of `compiled` is kept from one run to the next, and since #283 the interpreter works out
each call's refinements once, and since forge#67 the library's unit tests are built and run in a
Linux job of their own and the generated families are three jobs, and since #287 the slow
binaries are balanced by what their tests take of every core, golden's in two, and since then a
rename checks the renamed program as `t check` does, Windows builds none of the test binaries
it doesn't run, and `programs_check_the_same_every_way` is two jobs (below, Done). What's left is
under Next: Windows's job, the longest at 4.0 to 4.1 minutes, is two-thirds its build, the crate
compiled, which nothing tried made much shorter.
On #252's own run: macOS's `compiled` 6.9,
`programs_check_the_same_every_way`'s 6.0, `generated_more`'s and golden's 5.5, macOS's 5.2,
the rest 2.6 to 4.9. On #254's: Windows's 6.6 (its build 4.7), `generated`'s 6.3, `compiled`'s
and macOS's `compiled` 6.0, the rest 3.2 to 5.4, once macOS's had a runner, 15 minutes after.
`scripts/ci_times.py` shows the trend, and `scripts/ci_times.py RUN_ID` where one run's time
went.

That left out Sanitizers, `sanitizers.yml`, which `forge land` waits for as it does every run
of the head commit, though it isn't a required check: `compiled` again, with AddressSanitizer
and UndefinedBehaviorSanitizer, then with ThreadSanitizer, one after another in one job. It
took 10.0 to 15.6 minutes over its twelve runs to #254's, each pass 4.7 to 8.0, a minute of
it building the crate, as a change of `CC` rebuilds mimalloc and all after it. So it was the
longest wait whenever macOS had a runner: on #254's, 14.1 minutes where CI's longest job took
6.6. The two passes are now jobs of their own, side by side.

macOS's jobs were what waited longest, and least in T's hands: the owner chose, on 17 Dec,
that only a pull request that releases waits for them (Decisions, in `CLAUDE.md`), and forge's
`macos: releases` does that since. On
15 Dec GitHub's notice said "Due to capacity constraints, jobs targeting macOS arm64 runners
may experience longer queue times": seven macOS jobs that day got no runner in 15 minutes and
failed (#246, a53f312, forge#62, #248 twice, 3234d37, #249), each passing when re-run, `forge
land` again after. On 16 Dec both of #252's did, and on the re-run `compiled`'s waited 10
minutes more: of the 32 minutes from its push to its checks passing, 25 were macOS's runners'.
On 17 Dec both of #254's did: 22 minutes, 16 of them macOS's; and forge#64's, which brought
`macos: releases`, got none in three tries from 15:03 to 15:49. And a pull request's run beside
`main`'s waits for Linux runners too: GitHub runs 20 jobs at once for the account, and a run
of t-lang's is 17 (#249's four slow tests started 4 to 5 minutes late).

Before: #224 to #227 waited 15.5 to 19.7 minutes, one round each (retrospective 30), `generated`'s
job 14.7 of the last, as its `math::math_f64_as_mpfr` ran 11 minutes of it, alone for the last
6.3; since then `math` has `generated` to itself and every other family is in `generated_more`.

## What #243 did

On `main` at 4f00e9e, and on the pull request's own run:

- macOS, on a runner as slow as aa0bb0c's (golden 88 s both): 17.5 minutes to 14.1, `compiled`
  402 s to 293, `docs` 91 to 26, the build 4.9 minutes to 4.3. On a quick runner, 5.1 minutes.
- Linux's `compiled`: 276 s and 300, where the four runs before took 235 to 393, so no change
  that its runners' own let show.
- `docs`: Ubuntu's 59 s to 19 and 23, Windows's 72 to 31 and 20.
- Linux's runners vary too: golden's tests took 503 to 760 s over those six runs, and on the
  pull request's own run golden's job, 14.5 minutes, was the longest.

## Where it went, at 4f00e9e

- macOS, 14.1 minutes: the build 4.3, `compiled` 293 s, golden 88, the unit tests 62 (most of
  it `checking_a_program_leaves_the_libraries_as_they_were`), `docs` 26, `lsp` 26, `cli` 18.
- golden, 10.1 minutes: 533 s of tests, its four that go through every program side by side,
  each on every core: `golden` done at 5.2 minutes, `what_never_runs_changes_nothing` 5.5,
  `renaming_keeps_meaning` 8.5, `node_ids_are_unique` 8.9.
- Windows, 11.2 minutes: the build 5.5, the unit tests 103 s, golden 102, `lsp` 40, `docs` 31.
- Ubuntu, 9.2 minutes: the build 2.1, the unit tests 343 s, all but three done in 20 s, then
  `checking_a_program_leaves_the_libraries_as_they_were` at 2.1 minutes,
  `lowering_what_it_reaches_makes_what_lowering_it_all_makes` 4.3 and
  `programs_check_the_same_every_way` 5.7, each on every core.
- `generated` 11.0 (`math` 565 s, 301 to 565 over the last four runs), `generated_more` 7.1,
  `compiled` 6.4.

## Done

- A rename checks the renamed program as `t check` does, the libraries' bodies only typed
  (`src/rename.rs`): an editor's and a naming warning's fix's checked it with every library body
  checked in full, which a process works out once, about a second. So `t check` of a program of
  three lines with a variable `fooBar` took 1.34 s where `foo_bar`'s took 0.23 (0.25 now), a
  `--release` build's, and each of `lsp`'s 20 tests that rename 2 s here, as each starts a `t
  lsp` of its own: `lsp` on four cores here 62 core-seconds to 30 (16.8 s to 7.7), 37 s of
  Windows's 76 s of tests on `main`'s last run; `renaming` 338 to 310. And the test binaries
  Windows's and macOS's test jobs built and never ran are empty off Linux, `#![cfg(target_os =
  "linux")]`, and `compiled` on Windows alone: CI's build of the tests on four cores here 53.5 s
  to 48.7, the library 42 of either, and what's after it 12 to 7. And
  `programs_check_the_same_every_way` is two tests, `_even` and `_odd`, each of the programs at
  every other place in the order of their names, so two jobs: 68 s for both on eight cores here,
  and each half's `tried` 21 and 22. On CI, its own run and `main`'s after it (50728633192,
  50729206409): Windows's job 4.0 and 4.1 minutes, where it took 4.5 and 4.7 (its build 2m39s and
  2m44s, its tests 0.8 and 0.9 minutes, `lsp` 16.9 s and 18.0 where it took 37.3); the halves 2.8
  and 2.6, then 2.4 and 2.4, where the one took 4.1 and 4.3; `renaming` 2.8 and 3.6 where 3.7;
  macOS's `lsp` 10.7 s where 22.1. The longest of the pull request's: `lowering_what_it_reaches`
  4.1 (its build 1m41s, 1m31s on `main`'s run before), Windows's 4.0, `generated_rest` 3.8,
  golden 3.6; of `main`'s: golden 4.2 (its build 1m45s), Windows's 4.1, macOS's `compiled` 4.0.
  The runs took 4.5 and 4.8 minutes from their first job's start to their last's end, where #287's
  and `main`'s after it took 4.75 and 4.95.
- The build of the tests, tried and dropped (21 Dec 2026). rustc's passes on the library at the
  tests' `opt-level` 1, on four cores here (`-Ztime-passes`, by `RUSTC_BOOTSTRAP`): 42 s, of which
  about 20 the frontend and 22 waiting on LLVM, 20 of them its ThinLTO across the crate's 16
  codegen units, Cargo's "thin local LTO". With `lto = "off"` CI's build of the tests took 45.0 s
  where it took 53.1, the library 32.5 where 41.9, but the tests about 9% longer (golden 330
  core-seconds to 360, `renaming` 337 to 362, `generated_more` 377 to 415, `lsp` 62 to 68): even
  on Linux's jobs, maybe 20 s off Windows's, and every local run of the tests longer. And rustc's
  incremental compilation, its cache kept from `main`'s run for a pull request's (CI turns it
  off): built from #282's base, #282's change (`src/cgen.rs` and `src/cgen/cache.rs`) took 36.2 s
  where CI's way took 53.6, but #283's 50.3 where 53.3 and step 137's 55.7 where 53.7, most of it
  compiled again, with a cache of 0.7 to 1.4 GB; a build of nothing changed took 4.7 s.
- The slow binaries balanced by what their tests take of four cores here, each test alone and
  each binary whole (21 Dec 2026): `generated` had `math`, 361 core-seconds on threads of its
  own, beside `floats`, `laws`, `places` and `rebound`, 120 on a thread a test, and took 136 s, as
  golden's took 137 (530 core-seconds), where `generated_more` took 92 and `generated_rest` 83;
  CI's jobs for the two were the longest of #285's run and `main`'s after it. #285 had split the
  families by each test's time alone on CI's runner, which counts `math`'s 134 s on every core
  as the others' 124 on one each. Now `generated` has `math` alone, `floats` is in
  `generated_more` and the other three in `generated_rest`, and golden's `node_ids_are_unique`,
  218 of its core-seconds, is a binary of its own, `tests/node_ids.rs`, so a job: a pull
  request's run is 20 jobs, `main`'s 22. And the tails: `math` takes its functions longest first,
  as `sinh`, `tan` and `tanh`, 18 to 26 s of `f64`'s 1 to 28, started last in the order of their
  names, 90 s to 85; `step_by`'s test checks its nine types on a thread each and `values`' its
  five, each its binary's last test to start, as libtest starts them in the order of their
  names, which ended them alone for 29 s and 15; and `floats`, `maps`, `sums` and `float_places`
  keep what the C compiler made of their programs, as `math` does (`tests/shared/kept.rs`),
  `floats` 69 core-seconds to 46. On four cores here, with that kept: `generated` 92 s,
  `generated_more` 85, `generated_rest` 86, golden 80 and `node_ids` 55, beside `renaming`'s 84.
  On CI, #287's own run and `main`'s after it (50719839477, 50720489696), neither with the
  families' C kept yet, as a pull request's run saves none and `math`'s is in a directory of
  their own now: `generated` 3.7 and 3.3 minutes (136 s of tests and 111), `generated_more` 4.3
  and 2.9 (176 and 109, the first on a slow runner), `generated_rest` 3.3 and 3.0, golden 3.2
  and 2.9 (114 and 89), `node_ids` 3.0 and 2.3 (95 and 72), where `generated` and golden took
  5.3 and 3.9 on `main`'s run before. The longest were Windows's, 4.5 and 4.7 (its build 2m50s
  and 2m58s), and `programs_check_the_same_every_way`'s, 4.1 and 4.3; the runs 4.75 and 4.95
  minutes from their first job's start to their last's end.
- The library's unit tests in a Linux job of their own, `test (unit)`, by forge's new `unit-tests:
  linux` (forge#67): they're the crate compiled again, with `cfg(test)`, beside the crate the
  binaries and integration tests link, so every platform's test job built it twice. Building the
  tests after a change to the crate on CI's runners, all of it and then all but the unit tests,
  twice each in one job (run 50690345458): Windows 251 and 232 s, 147 and 148 without; Ubuntu 115
  and 118, 73 and 73. The unit tests alone took 116 s and 61, the plain library 114 and 59. What
  they test is the same on every platform, as golden's is: a unit test of what isn't goes in
  `tests/` (`CLAUDE.md`).
- Windows's build, tried and dropped: Defender's real-time scanning, off and on in turn in one job,
  changed nothing (run 50692859485): 125, 141 and 129 s on and 124, 123 and 125 off on an EPYC
  9V74, 173, 169 and 171 and 173, 171 and 170 on a 7763. A Dev Drive for `target` (by `diskpart`
  and `Format-Volume -DevDrive`, trusted, as the repo's actions don't allow `setup-dev-drive`): 269
  and 241 s, as the plain runner's 251 and 232. What varies is the runner's CPU, by a third.
- The generated families in three binaries, each a job and about a third of their time:
  `generated_short` took 76 s of Ubuntu's test job, which had become the longest. Each test alone
  on CI's runner, one at a time (run 50692976080): `generated_more`'s 478 s (247 side by side on
  four cores), `generated_short`'s 152 (76), `math`'s 134 (97). So `generated` has `math` and
  `floats`, `laws`, `places` and `rebound` (124 s alone); `generated_more` `captures`,
  `enumerate_index`, `inclusive`, `items`, `maps`, `semantics` and `step_by` (264); and
  `generated_rest`, which was `generated_short`, `counts_inferred` and `open_bounds` too (243).
- The tests at `opt-level` 0 on Windows alone, reckoned again with the crate built once: its
  build 158 s and its tests 72 on the branch's run, so a build 3.7 times as quick and tests 3.5
  times as long, as here, would make its job about a minute longer, not shorter.
- Both, on the branch's run (50695123810), every job and macOS's: 5.3 minutes from its start to
  its last job's end. Golden 4.9 (its tests 200 s), Windows 4.2 (the build 2m38s), `generated_rest`
  3.7 (136 s), macOS 3.6 (the build 2m04s), `generated_more` 3.5 (120 s),
  `programs_check_the_same_every_way` 3.4, `lowering_what_it_reaches` 3.2, `generated` 3.0 (118 s),
  `compiled` 2.9, macOS's `compiled` 2.6, Ubuntu 2.6 (the build 1m12s), `renaming` 2.4 and `unit`
  2.2 (37.5 s). On `main`'s last run, 3991804: Windows 6.0 (the build 4.3), Ubuntu 6.2 (2.4) and
  macOS 6.7 (4.1). A pull request's run is now 19 jobs, `main`'s 21 with macOS's two, of the 20
  GitHub runs at once for the account; only the dozen that take minutes count for long. On #285's
  own run: `generated` 5.0, golden 4.9, `programs_check_the_same_every_way` 3.8, `renaming` 3.7,
  Windows 3.3 (its build 2m09s), the rest 2.0 to 3.0. On `main` after it (8735667): `generated`
  5.3, Windows 4.6, `programs_check_the_same_every_way` 4.1, golden 3.9, `generated_rest`,
  `renaming` and macOS's `compiled` 3.6 to 3.7, macOS 3.4, Ubuntu 3.3, the rest 2.6 to 3.1.
- The interpreter's run-time refinements, worked out once where they were worked out at every
  call: the refinements written in each type, what each predicate reads (the names it names,
  its measures and its sides of an `==` of whole values found at the call), the measure each
  measure call calls and its body, and the `old(..)`s of each body's loops' invariants, each
  kept by where it is in the program, or by node. The measures' maps and the interpreter's own
  hash with `Fx`, a failed refinement's message is made only when one fails, and a refinement's
  measured values are a list. `math` checks and lowers each function's program once for its run
  and its C (`run_files_and_build_c`), and keeps what the C compiler makes where CI says, as
  `compiled` does. `asin`'s program of `f64`, run on one core here: 35.4 s to 20.3. On four
  cores here, CPU time of each binary beside `main`'s (another session's tests took 12 of the
  container's 16 cores, so wall time says less): `math` 689 s to 413 (wall 204 to 117; 184 to
  108 with the machine quiet), `generated_more` 613 to 543, golden 554 to 544, `compiled` 547 to
  544, whose C compiler, not kept here, is most of it. And what's kept is copied by `cp` on
  Unix, where the test copied it itself: `compiled` failed on this change's first run, a program
  copied as another thread started one "Text file busy", which a test of eight threads taking
  and running a hundred each makes every time with the old copy. On CI, its two runs and
  `main`'s after it (3991804): `generated`'s job 3.4, 3.6 and 2.7 minutes, where `main`'s five
  before took 4.1 to 6.8 (`math` 123, 141 and 97 s, 231 on c0a339e's); `compiled`'s 2.3 and 2.7,
  and macOS's 2.4 where it took 5.5, their C compiler's work kept. The longest then: macOS's 6.7
  (its build 4.1), Ubuntu's 6.2 (2.4) and Windows's 6.0 (4.3), then `generated_more`'s, 3.9 to
  5.6 over the three.
- `opt-level` of the tests, on four cores here: at 2 their build takes 104.5 s where it takes 82
  at 1, and golden takes 124 s where it took 141, `generated_more` 151 where 167: what the tests
  win, the build loses, and every job builds. At 0 the build takes 22 s, and the tests that run
  on Windows take 209 s where they take 59 (`lsp` 17 to 75, `cli` 15 to 47, the unit tests 6 to
  27), 3.5 times as long (below, Next).
- What checking a program costs, in what golden's `golden` does, profiled with `pprof` on four
  cores here: checking 80%, of which the library bodies lowering reaches, checked in full for
  each program (`finish_library_fns`), 23%, the copy of the libraries' checker each starts from
  (`check::start`) 10%, the copy of their syntax (`load::load_for`) 6%, and the renames of the
  naming warnings' fixes 5%, of about 20 programs, as each checks the program again; the
  interpreter 16%.
- What the C compiler made of each program of `compiled`, kept from one run to the next: by
  forge's new `test-cache` (forge#66) in `test (compiled)` and macOS's, which gives each slow
  test's job a directory, `FORGE_TEST_CACHE`, and in the sanitizers' jobs, which do the same
  themselves. Each entry is named by a hash of the C, the flags and the compiler's `--version`
  (`cgen::keep_in`, which only `compiled.rs` calls); a run starts from the last one's on its
  branch, else on `main`, for the runner's image, and one that isn't a pull request's keeps what
  it used and saves it if it made anything new. Tried by two runs on a branch, cold then warm:
  `compiled`'s job 4.2 minutes to 2.4 (its tests 166 s to 70), macOS's 5.4 to 3.5 (188 to 96),
  the sanitizers' 4.5 and 5.5 to 2.9 and 3.3 (205 s and 246 to 85 and 114). Each restored in
  seconds: 2.7 MB on Linux and 2.4 on macOS, ThreadSanitizer's 223, as its runtime is in each
  program. On four cores here, 150 s to 55, of 1,363 compiles. What's left is the build, about a
  minute, and the interpreter's run and the checking of each program. On the warm run, the longest
  were Windows's 6.5 minutes (its build 4.5), Ubuntu's 5.4 (1.8) and `generated`'s 5.2.
- Sanitizers' two passes side by side (#256), `sanitizers (address)` and `sanitizers
  (thread)`, `CC` set for the whole job so each keeps a build cache of its own. On its own run,
  with no cache yet (each built for 1.2 and 1.6 minutes), 5.5 and 7.2 minutes, its tests 239 s
  and 325, where the one job took 10.0 to 15.6. The pull request waited 7.2 minutes, for
  `sanitizers (thread)`, macOS having its runners; then macOS's `compiled` 6.5, Windows's 6.4
  (its build 4.6 minutes, 2.8 on #252's), `compiled` 6.0, the rest 3.2 to 5.5.
- `math`, timed by function on four cores here: 186 s, of 830 core-seconds over its 50
  functions' programs, the longest `asin` of `f64`, 60. So it's what they all take, not one
  that's longest: a function's cases in several programs would make it no shorter.

- What checking a program costs whatever the program is, profiled with `pprof` on one core at the
  tests' `opt-level = 1`: `fn main() {}`, checked, lowered and run, 50.5 ms to 27.0.
  - Polymorphic recursion's graph, 21% of it: every edge goes from a package to one it depends
    on (M2 of `docs/14-packages.md`), so the libraries' uses are found once, as they're checked
    (`keep_library_graphs`), and a program's checking finds only its own and goes through only
    the part of the graph its edges reach and are reached from, as a cycle that makes types
    bigger has one of them (`polymorphic_recursion_after`); `assoc_regular`'s the same.
    `programs_check_the_same_every_way` works out the whole of both graphs again for each
    program and compares the uses and what's found: taking a program's instances out of what's
    found hangs it (a program whose polymorphic recursion goes unseen is lowered for ever), and
    finding the libraries' impls' again fails it on every program.
  - `law_pairs` borrowed the impls rather than copying all of them for each law, 4.5%; lifting
    copied each impl and trait whole, method bodies too, before replacing their methods, 7%,
    and now skips looking in the bodies `Program::flat` says declare nothing, 3%; `flat` hashes
    with `Fx`, as every pass through all the functions asks it of each library one.
  - Function bodies are `Arc`s, shared with the libraries' `Program` until one changes
    (`Arc::make_mut`, as a closure's already were), so loading a program copies the libraries'
    signatures and not their bodies, 13% with dropping them; and the checker's functions
    (`FnDef`) the same, 4%.
  - What `t build --emit-c` makes of every program in `tests/t`, and of T's 21 programs, and
    what it says, the same bytes as 0.143.0's. `t check`, a `--release` build beside 0.143.0's,
    best of 15: `fn main() {}` 246 ms to 227, t-chess 423 to 401, t-fmt 4.36 s to 4.31;
    `--emit-c` of `fn main() {}` 281 to 258.
  - On four cores here, the tests' binaries beside `main`'s: `generated_more` 195 s to 164,
    `generated_short` 87 to 59, golden 176 to 136, `renaming` 119 to 84, `compiled` 171 to 150.
    The families of few long programs, `maps` and `step_by`, didn't move; `captures` 38 to 25.
  - On its own run, beside #252's: golden 256 s to 162, `generated_more` 254 to 163,
    `programs_check_the_same_every_way` 259 to 161 with the graphs compared too, `renaming` 157
    to 117, macOS's `compiled` 280 to 237. Linux's `compiled`, 176 to 268, and `generated`, 174
    to 294, had slower runners: their jobs took 5.7 to 7.7 and 6.2 to 11.0 minutes on `main` on
    14 and 15 Dec, 6.0 and 6.3 here.
- golden's `golden` and the docs' programs run on Linux alone, as golden's other tests did: what
  a program does in the interpreter is the same on every platform, its streams and files in
  memory, a NaN's bits not said, and a path shown with `/`. Of CI's runs from 15 October to 15
  December, `golden` failed on Windows alone once, for a path shown with `\`, which `cli.rs`
  found too, and on macOS alone never. They took 80 to 90 s of macOS's job (216 on #249's slow
  runner) and about 100 of Windows's. `examples` still runs everywhere.
- `generated_more` split by what each family takes, each of its 106 tests timed alone: the
  longest 97 s (`maps::generated_maps_many`), then nine of 50 to 90, so no one test was worth
  making shorter. Its 13 families that take longest stay; the other 33, 30% of its time, are
  `generated_short`, which isn't in `slow-tests`, so Ubuntu's test job runs it, with no job
  added: that job took 4.6 minutes where `generated_more`'s took 7.8 to 8.7. On four cores
  here, `generated_more` 196 s and `generated_short` 86.
- On #252's own run, which had both: `generated_more`'s job 5.5 minutes (254 s of tests,
  where it took 388 to 437), Ubuntu's 4.9 (`generated_short` 85 s), Windows's 4.1 (the build 2.8,
  golden 0.4 s), macOS's 5.2 (the build 3.3, `lsp` 34 s, `cli` 20) on a quick runner.
- The golden split (#244), over the runs on `main` and pull requests since: golden's job 4.8
  to 6.0 minutes and `renaming`'s 3.8 to 5.0, where golden's took 9.0 to 13.0 over the eight
  runs before.
- The interpreter's run-time refinements copy less: one borrows its predicates from the
  program, keeps only the names they read, and a measure reads through references where the
  value is, rather than copying all of what they point to. Profiled with `pprof` (as `perf`
  can't run here), `atan`'s f64 vectors took 92 s to 44.6; `math_f64_as_mpfr` on four cores
  here 303 s to 170; the whole suite on 64 cores 9.1 minutes to 7.9, `generated_more` 128 s
  to 89.
- The library's unit tests that go through every program, `programs_check_the_same_every_way`
  and `lowering_what_it_reaches_makes_what_lowering_it_all_makes`, have a Linux job each, by
  forge's new `slow-unit-tests` input (forge#62): it runs the library's tests that a filter
  matches, and Ubuntu's job starts the library's test binary with a `--skip` for each. They
  read what the library doesn't export, so couldn't be integration tests. The third,
  `checking_a_program_leaves_the_libraries_as_they_were`, stays: 70 s, less than a job's build.
  On the change's own run, Ubuntu's job took 5.5 minutes (the build 2.4, the unit tests 70 s),
  where it took 9.2 to 12.4; `programs_check_the_same_every_way`'s 5.7 (the build 1.4, the test
  250 s), `lowering_what_it_reaches`'s 3.6 (115 s).
- macOS's `compiled` in a job of its own, `test (compiled, macos-latest)`, by forge's new
  `macos-slow-tests` input (forge#61). On #246's own run, on the slow runner (`compiled` 299 s),
  macOS's test job took 7.1 minutes and `compiled`'s 8.2, where the one job took 13.5 to 18.5 on
  it; the longest was Ubuntu's, 12.4. `scripts/ci_times.py` calls the new job `macos/compiled`.
  On `main` at a53f312: Ubuntu's 9.7, macOS's 8.2 and 7.6, the others 4.8 to 8.2. GitHub's macOS
  arm64 runners were short that afternoon, as its notice said: one macOS job of #246's last run
  and one of a53f312's got no runner in 15 minutes and failed, each passing when re-run. In the
  last 60 runs of t-lang, forge, tcalc, t-libs, t-fmt and almanac before, none had.
- golden's four that go through every program, timed alone on four cores here:
  `node_ids_are_unique` 155 s, `renaming_keeps_meaning` 157, `golden` 102,
  `what_never_runs_changes_nothing` 99. Of `node_ids_are_unique`'s 590 core-seconds, 430 read
  the programs' `Debug`, 24 GB of it, the libraries' nodes with each program's, a character at
  a time: it now goes from one byte that starts something to the next, 65 s, saying the same of
  every program and of two altered copies of each. `renaming_keeps_meaning` is a test binary
  of its own, `tests/renaming.rs`, so a job of its own in CI; golden's others are about 720
  core-seconds here, it about 630.
- `checking_a_program_leaves_the_libraries_as_they_were` runs on Linux alone, as its siblings
  do: most of macOS's 62 s of unit tests, and of Windows's 103.
- On #244's own run: golden's job 5.8 minutes (270 s of tests), `renaming`'s 4.2 (165 s); the
  unit tests 4.9 s on macOS and 6.8 on Windows. The longest was macOS's, 13.5 on its slow
  runner (`compiled` 348 s, the build 3.9 minutes), then `generated_more`'s 10.1 and Ubuntu's
  9.6.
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

- The build of the tests, Windows's most: 2m50s and 2m58s of its job on #287's run and `main`'s
  after it, where Linux's took 1m14s, the crate once, then the bin and the test binaries. It's
  compiling, not linking: `rust-lld` made it 0 to 8% shorter, no debug information 11%, both
  13% (run 49982947997); the frontend and LLVM about half each, and what else was tried, above
  (Done). And Windows's `cargo test` updates crates.io's index first, 3 to 7 s, which Linux's
  doesn't, from the same cache.
- What's left of Windows's tests, `lsp`'s renames checked as `t check` checks: `cli` 15 s, `git`
  8.5, `tree_sitter` 5.2, `fmt` 3.9, `lsp` about 17, of 76 on `main`'s last run, one binary after
  another.
- What's left of `compiled`, its C compiler's work kept: checking the 2,500 programs that don't
  check, to know they don't, and the interpreter's run of the rest. A step that changes what
  programs reach of core compiles most of them again: of the 857 programs of `tests/t` that
  `t build --emit-c` makes C of, 0.142.0's C was the same as 0.141.0's for 63%, and 0.143.0's as
  0.142.0's for 78%.
- What's left of what checking any program costs, of `fn main() {}`'s 27 ms: the copy of the
  libraries' checker each starts from (`check::start`), 16%, spread over its maps (the law
  posts, the refined signatures and `Info::instances` most, 2 to 3% each); the library bodies
  lowering reaches, checked in full for each program (`finish_library_fns`), 12%, which a cache
  of what checking each adds would save after the first; the copy of the libraries' syntax
  `load::load_for` makes, signatures now, 9%, and dropping it, 5%; lifting every library
  function, 9%. Of golden's `golden`, `finish_library_fns` is 23% and `check::start` 10%
  (above, Done): a cache of the first would go through how `check/parallel.rs` takes in what a
  body's checking adds, and the ids of the nodes it makes up, and the tests would then check
  each library body in full once, where `t run` checks those it reaches each time.
- `math`, the interpreter on the slow paths: 108 s on four cores here, from 184. What's left of
  `asin`'s profile: making each call's refinements, 24% (`refined_at`), of which their values,
  copied with each name as a `String`; checking a refined variable's refinement each time it's
  used, found by its slot in a map (`Interp::ptr`), 5%; what's dropped looked through for what
  would leak (`Interp::dead`), 5%.
- From forge-config's `ci-speed.md`, which forge-config#67 dropped: whether every pull request
  needs all of `generated`, golden and `compiled`, or the weekly run could carry some of it.
- Then maybe tests split into those for every platform and those for the home server only (a
  forge decision first).
