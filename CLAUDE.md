# t-lang: notes for agents

## Backlog

What's next is tracked in `BACKLOG.md` at the repo root. It's shown as it stands on the
default branch, so it has to be true there.

- Sections: a `# Backlog` title, then `## Now` (one ordered list, in order), `## Later`,
  `## Done`. Later may be grouped under `###` headings; Now may not. Every item under Now
  is numbered `1.`, so that adding or removing one doesn't renumber the rest.
- An item is one list item of a line or two, and something that can be finished. If it needs
  more, it links to a details file as a plain Markdown link
  (`1. [Jump and fast fall](backlog/jump.md)`), deleted when the item is done. A details
  file starts with a link back, `[← Backlog](../BACKLOG.md)`, above its title. A standing
  practice (read the feedback first, audit the data) isn't an item: it goes in the repo's
  `CLAUDE.md`.
- An item that can't start before a date starts with it: "From 17 Dec: …". An item only the
  owner can do (a decision, a key, a setting on their account) starts with "Owner:".
- An item for the strongest model, as it's long, hard or read by others (a design, a book),
  starts with "Deep:"; a routine one (a pin bump, a rename), with "Light:". The rest take the
  default. A date goes first: "From 3 Jan: Deep: …". Which model and effort each means is
  agents' to say, in one place: no backlog names a model.
- Keep it current: move what you finished to Done in the same change, and put new ideas
  under Later instead of leaving them in the chat. Don't invent items.
- Done is newest first, a line each. It keeps about the last ten; git has the rest. A line
  needs no number for the pull request it goes in with (`git blame` finds that one), so don't
  guess it; name others that exist already, like another repo's (`(forge#59)`).
- Name an item by its words or its details file, not by its number: numbers shift when an
  item above it is done. Told a number, say the item's title back before you start.
- On "go", read `BACKLOG.md` and continue with the first item under Now that you can do:
  not the owner's, and not one still waiting for its date. Tell the owner which of theirs
  are waiting.
- Finish what you start, a thread in the cloud too: merge your own pull request once its checks
  pass, even if that releases or deploys, then deploy it, see that it works and go on to what's
  next. Don't stop at "ready for review" or wait for my yes, unless this file says so of the
  change. Ask only about what's out of the ordinary: money, deleting data, rewriting a public
  history, or what only I can judge or do. That's an "Owner:" item, and you go on with the rest.

T is a project that spans several repos (t-lang, t-libs, tcalc, t-nonograms, t-maze,
t-metal, t-life, t-fmt, t-mnist, t-grep, t-aoc26); this is its main repo and holds the one backlog.
t-aoc26 is Codex's Advent of Code, private and not managed by forge: its pin is in its
`ci.yml`, and its `FRICTION.md` grows each day. Nothing there requires the checks,
so `gh pr merge --auto` merges at once: bump `T_VERSION` and `T_SHA256` together, wait for the
`examples` job, then merge.

## Decisions

The language's decisions are in each step's doc, `docs/NN-*.md`, under its own
`## Decisions`. Decisions about the repo itself:

- Every function in core, alloc and std that isn't exported says its `with`, `with {}`
  where it has no effects (retrospective 20, 0.109.1). One that says none has its effects
  inferred, so it's checked in full on every `t check` rather than only typed:
  `core::float::dec`'s took an empty program's check from about 100 ms to 180. The test
  `library_functions_say_their_effects` lists any that don't.
- macOS's jobs run on the pull requests that release, those that change the version in
  `Cargo.toml`, on Mondays, and when a run is started by hand; the other pull requests and the
  pushes to `main` test Linux and Windows (the owner, 17 and 25 Dec 2026). GitHub has been short
  of macOS runners since 15 Dec: 8 of the 21 pushes that tested macOS from 17 Dec got none, and
  turned `main` red with nothing wrong. No release goes out to Homebrew that no macOS ran. A
  problem on macOS alone shows on Monday, or holds up the next release.
- Until 1.0, breaking changes are fine: pick the cleanest design now, not one that stays
  compatible (the owner, 20 Oct 2026).
- A change of style alone, in T code or in what the docs advise, is made only if it could be a
  lint, at least an optional one. What can't be said as a lint is taste, and is left as it is
  (the owner, 24 Oct 2026).
- T's book changes in editions, each a `Deep:` item that reads the book whole and revises it in
  one voice; the reference changes with every step, in its pull request. Between editions a
  step keeps the book's code passing with the smallest fix, so the book can be out of date but
  never wrong. Both are on GitHub Pages, at `lkurcak.github.io/t-lang` (the owner, 19 Dec 2026).
- The book is a program a chapter: each builds one small program that runs, and T's features
  arrive as it needs them (the owner, 22 Dec 2026). Its outline is its preface,
  `book/00-preface.md`.
- T learns to say and prove a program's claims itself, "sorted" too, by T functions called in
  claims and T functions as proofs. Lean is for what's still out of reach after that, for whoever
  wants it, and is no crutch: that it could prove something is never a reason for T's checker not
  to try. T doesn't become a full proof assistant, or get a second language for proofs of its own.
  And code with nothing proved of it stays fine to write (the owner, 22 Dec 2026).

## The site

T's site, `lkurcak.github.io/t-lang`, is the README, the book, `docs/reference.md`, the library
from its doc comments and the design notes as an mdBook (`site/book.toml`), built by `python3
scripts/site.py`, with the mdBook `pages.yml` pins on `PATH` or in `$MDBOOK` and the checkout's
`target/quick/t`, or `$T`, whose `t doc --out` writes the library's pages, into
`target/site/book`. `pages.yml` builds it on a pull request that changes them and publishes it
from `main`. What core, alloc and std export has a doc comment, whose first sentence says what it
is alone, as lists show only that (`docs/142-library-pages.md`; `tests/api.rs` asks for one, and
runs the examples in them, `docs/144-examples.md`). A new design note is on it with
nothing added, as its `SUMMARY.md` is written from the notes' titles in the order of their steps,
and a new page of the book's by its file's name, unless that's in capitals; a link to a file
of the repo that isn't a page goes to GitHub, and one to a file or a heading that isn't there
fails the build.

## The book

`book/` is T's book: a preface, ten chapters, a program each, and four appendices. It and the
reference move at two speeds.

- The reference changes with each feature, in its step's pull request.
- The book changes in editions, each a `Deep:` item that reads it whole and revises it in one
  voice. Patched by every step, it would become a second reference: each step adds its
  feature's paragraph, and nobody keeps the path through it or what it leaves out.
- Between editions its code is checked on every pull request, so it's never wrong, only out of
  date. A step that breaks a listing, or changes the words of a message it shows, makes the
  smallest fix that passes. A step that makes a passage out of date (a workaround it makes
  needless, a better way to write it) adds a line to `book/NEXT.md`, what the next edition takes
  in. Each retrospective reads that, and puts the next edition on Now when it has grown or
  something central has moved.
- Day 3 of t-aoc26 is the case for the list: "write this invariant" kept compiling after 0.131.0
  made it needless, and no test would have said so.

`tests/docs.rs` runs the book, and its header says how a block is marked. A listing is a file
(`rust,file=race.t`) or a part of one (`part=least`), which a later block of the same name
replaces. A `text` block that starts with `$ ` is a session: `sh` runs its commands in a
directory of the files as shown before it (`text,finished`: as the chapter ends), with the
test's `t`, and what they print is compared line for line. So the book shows no message that
`t` doesn't print, a listing that no session has is refused, and so is a message outside a
session, or one in appendix B's tables that no session shows. The site shows a listing's file
name above it (`scripts/site.py`).

What an edition keeps to:

- A refusal it shows is a true one, where the program as written could go wrong: an index that
  may be out of range, a count that may overflow. No step makes those pass, so the book doesn't
  break as the checker learns. What the checker can't prove though it's true is kept to chapter
  7, about its limits, where a step that proves more takes a passage's point away.
- It says what it leaves out, and where the reference has it: "What this book left out", in
  chapter 10.
- Before it's done, a reader with only the book writes three small programs: a fresh agent, in
  a directory that holds `book/*.md` and a copy of `t`, told to read nothing else of T's. What it
  trips on is fixed in the book, or goes on the backlog if it's `t`'s to fix. Its programs come
  from across the chapters and aren't the book's own with the nouns changed: the first
  edition's first reader was handed three that never came near chapters 3, 7, 9 and 10, and its
  second, four that were each a listing away. Both knew Rust, and crossed on it what the book
  left unsaid: ask it to say where.

## What's outside T

A soundness argument that rests on what something outside T can't do, C, a driver or a device,
is tried on this machine before the step merges, with a program that would break the argument
if it could. Step 113's said a GPU's kernel touches only the GPU's memory; this machine's driver
lets it write the host's (HMM), and retrospective 24 broke a refinement from safe code with it.
A lemma older than this rule was tried by nobody: C5 of `docs/33-c-backend.md` said the page below
a stack stops one that runs out, and a frame bigger than the page stepped over it into the next
thread's stack, from 0.56.0 to 0.145.2.

## Math functions

A change to `core/float/math.t` or `core/float/fix.t` is checked against MPFR before it
merges, as CI can't tell a fast path that's a little off (its vectors are the hardest of
random inputs, which a fast path rounds right even with its rounding test turned off): every
input of each `f32` function it touches, `scripts/math/check.sh <fn> f32 all`, and millions
of `f64` ones, `... f64 bits N`, `range` and, of a series of a small argument, `log` (every
magnitude alike, which a uniform range leaves out). The bound of each path it adds or changes
is measured, as a bound that misses a term gives right answers until a margin runs out:
`scripts/math/error.py <fn> <lo> <hi> '<C of x>'`, which can call what core doesn't export;
the greatest error must be below what its comment says (step 107 found `atan_quick`'s 2^-65.8
reached 2^-65.65; retrospective 22, `exp_m1`'s series at 2^-68.9 where it said 2^-76 and
tested with 2^-72, which gave wrong answers since 0.110.0). And `scripts/math/coverage.py
<fn>...` lists the branches of what it touches that random inputs reach and two vectors or
fewer do: each gets a search in `scripts/math/vectors.c`, or the PR says why it needn't.
Regenerate `tests/math/vectors.txt` with `vectors.c` if a function's inputs or answers change,
or a search is added.

## Building `t`

To try a change, build `t` with `cargo build --profile quick` and run `target/quick/t`, which the
scripts here use unless told otherwise; a test that wants optimizing runs with
`cargo test --profile quick`, not `--release`. Built incrementally, it rebuilds in 7 to 18 seconds
after an edit to a function's body, where `--release`, one codegen unit and fat LTO, takes 100 to
130, and it checks 5 to 10% slower. So a `--release` build is for what's timed, below, as releases
are built that way: agents' 413 `--release` builds took 12.5 hours in the 12 days to 9 December.

## Speed

A change to the C backend (`src/cgen.rs`, `src/cgen/shim.h`), to how programs are compiled, or
to float code in core is run through `bench/float/run.py` before it merges, beside the last
release's `t` (`--t`), and the PR says what moved. It checks every build gives the same answer
to the bit, so a change that alters one fails it (`docs/105-float-speed.md`).

Each step's PR says what `t check` takes, best of 7, of `fn main() {}`, t-chess's `main.t` and
t-fmt's `main.t`, and what `t build --emit-c` of `fn main() {}` takes, a `--release` build beside
the last release's `t`. `t check` reads the libraries' bodies only for their types; every `t run`,
`t build` and `t test` checks in full those it reaches (step 120). Checking them all went from
0.70 s at 0.110.0 to 1.10 s at 0.126.0 with no step measuring it (retrospective 25). Each
retrospective takes the same numbers against the release before its first step, each program at its
commit pinned to that release: what each step calls noise adds up (t-fmt's check, 6.0 s at 0.122.1,
was 6.4 s at 0.126.0).

Those are taken as soon as a change works, before its tests and docs are written, and again on
the pull request's last commit, its `t` and the release's run in turn, 15 rounds, best and
median: step 130's said t-fmt's check moved 0.5% where it moved 3 to 4% (retrospective 29).
0.132.3's first fix, groups by what names mean, had its docs, its mutations and every program's
tests passing when they showed t-fmt's check had doubled, and wasn't merged
(`backlog/groups.md`).

Those programs check, so their proofs mostly succeed, and early: a proof that fails looks at
every case, and none of them times one. A function the checker refuses, or whose effects are
inferred `panic` from a proof that fails, can take far longer: step 124 made one of two nested
loops, the inner enumerated, take 23 seconds where it took 0.2, and retrospective 27 didn't see
it (retrospective 28; "What a lemma follows from" in `docs/61-proof-search.md`). Each
retrospective times the programs its random probes make, refused ones too, beside the release
before its first step's `t`: `scripts/time_checks.py OLD NEW DIR`, and `scripts/loops.py DIR`
makes some, of nested loops over ranges.

## Checking bodies at once

A package's function bodies are checked on several threads, each with a copy of the checker
(`src/check/parallel.rs`, `docs/119-parallel-bodies.md`). What a body's checking adds to the
checker is taken in from the threads, by key (`absorb`) or in order (`Done`), and what one
body's checking reads of another's is sent to them (`Update`): a new field of the checker that
bodies write or read across goes there too. `programs_check_the_same_every_way` and
`libraries_check_the_same_every_way` compare all of it with checking one at a time.

## What a walk keeps, and what's put aside

What the refinement walk keeps for the whole function, a field of `Walk` that isn't in its
`State`, is read on every path: so it's worked out from nothing a path knows, the signatures and
the laws alone, or said under a fact of the path's own (`assume_tree`'s token). A path that's
never taken, the `if` of a `false`, proves anything, and `Walk::moves` kept what one proved:
every `for` over an iterator's type proved anything after it, from 0.99.0 to 0.132.0
(retrospective 27). And what `Checker::body` sets for the function it checks, `Checker::nested`
puts aside for the function a nested one is in (`scope::Outer`): its bounds' equations weren't,
since 0.8.0. `what_never_runs_changes_nothing` (`tests/golden.rs`) tries both, on every program
in `tests/t`.

## What a place is found through

A rule that reads one place at two points, with code between that it lets run, holds what the
place is found through as well as the place: each reference or box short of a `*`, which that
code could point elsewhere without touching the place. A call's borrows taken after its other
arguments do (`build::Pin`, lemma A5 of `docs/83-sources.md`), and a `match` whose guards run
between its runs does (`Loan::shallow`, lemma G2 of `docs/129-guards.md`). Step 129's held `*r`
alone, and a guard's `r = b` had the arm bind from `*b`: safe code read address 4096
(retrospective 29). Probe each such rule by re-pointing what its place is found through, `r =
b`, `s.r = b`, `*rr = b` and `*s = ..`, in the code between.

## What isn't asked again

A rule that doesn't ask a proof again, as one that knew more failed it, rests on the logic
proving no less from more facts, which its limits break: 64 lemmas of products, 512 cases, 400
constraints, numbers that fit an `i128`. 0.139.1's lemma O3 of `docs/130-one-way.md` was tried on
every program in `tests/t`, where nothing it skipped would have been proved; of 1,500 random loops
made to reach it, 37 had a proof it skipped that would have been, and two were refused that
0.139.0 took (retrospective 30). Before such a rule merges, a scratch build that asks each
skipped question anyway, and says which succeed, is run over random programs that reach it
(`scripts/guess_loops.py` for the walks with guesses), not only over `tests/t`, whose proofs
were written to succeed.

## Tests

A new generated family is a module of `tests/generated/` (see its `main.rs`), not a test
binary of its own: cargo runs test binaries one after another, and a family alone in one
leaves all but a core or two idle while it runs. The families are in three binaries, a job each
in CI and each about a third of their time: `generated` (`main.rs`), which has `math` and little
else, `generated_more` (`tests/generated_more.rs`) and `generated_rest`
(`tests/generated_rest.rs`). A new one goes in whichever's job `scripts/ci_times.py` says takes
least. A family's share is the CPU time of its tests side by side, not one test's time alone:
`math`'s took 134 s alone on CI's runner, as the four families beside it then took 124, but on
every core, 361 core-seconds here to their 120, and the binary of all five was the longest job.
CI's log has when each test finished (`gh run view --job ID --log`).

A test binary that takes minutes on Linux is named in `slow-tests` in
`.github/workflows/ci.yml`: there each has a job of its own, side by side, and the test job runs
the rest one after another. A pull request waits for the longest job, so a new long binary
belongs on that list, and one that outgrows the others is split. One whose tests are the same on
every platform, so run on Linux alone, is `#![cfg(target_os = "linux")]`, empty elsewhere:
Windows's and macOS's test jobs build every test binary, and those that ran nothing there were 40%
of what CI's build took after the library, here. A unit test of the library's
that takes minutes, one that sees what it doesn't export, is named in `slow-unit-tests`, by a
part of its name: a job of its own runs it (forge#62). The library's other unit tests run on
Linux alone, in `test (unit)` (`unit-tests: linux`), and no platform's test job builds them, as
they're the crate compiled again: so a unit test is of what's the same on every platform, and
what isn't is tested from `tests/`.

A test of many programs runs them on every core, with `tests/shared/cores.rs` and mimalloc: on
macOS and Windows every binary runs in one job, one after another, and `docs.rs`, on one core,
took 91 seconds of macOS's. And it starts no process with a `pre_exec`, which makes the start a
fork of the test's whole memory, its checkers' gigabytes, for each: `compiled.rs` took 7% longer
for it on four cores, and 70% on 64.

A test written for one part of a change is run with that part taken out, and must fail: of
0.138.2's, one written for the first walk's pins passed without them, as what it pinned was never
tried, and one for a start said by an earlier guess passed without the guess, as an equality fact
said it too.

Before a pull request is opened, the whole local run has finished, and clippy has run as CI runs
it, on stable, whose lints differ from nightly's (retrospective 23: #184's first run failed on
one, and #183's was cancelled for a test that finished after it was opened):
`rustup run stable cargo clippy --workspace --all-targets --all-features --locked -- -D warnings`.
And `cargo fmt --all --check` passes: #188's first run failed on it.

Before a pull request is queued to merge, as merging a step's releases it, each program of T's
passes its own `tests/run.sh` on the branch's `t`, with `target/quick` first on `PATH` and
`T_LANG` the checkout: t-fmt, t-grep, t-libs, t-life, t-maze, t-metal, t-mnist, t-nonograms, tcalc
and t-aoc26 (`bash tests/run.sh`). Step 120's tests passed, and t-mnist's trainer on the GPU didn't
build: its kernels, a dependency's, reached what nothing in the tests did.

Once one is queued, watch it to the merge, a pin bump's too: GitHub's auto-merge misses about one
merge in 250 and says nothing (retrospective 26: t-lang#201 and t-maze#75 sat `CLEAN`, every check
green, for 10 and 20 minutes until merged by hand). If it's still open a minute and a half after its
required checks pass, merge it with `gh pr merge N --squash`: that merges as the owner, so the
release still starts, and fails harmlessly if auto-merge got there first.

A step isn't done until each program's pin has moved to its release: once the release's builds
are up, `forge bump` opens a pin bump in every repo forge manages (t-aoc26's is by hand), each
watched to its merge as above. Step 128's chat ended without one, and the pins sat at 0.135.0
until retrospective 28 opened them.

## Testing a new rule

A rule of the checker's gets a generated family (above) before its release. The holes that
retrospectives found were mostly in what a family held fixed, so vary, each with an honest and a
lying program, run under `--interp`:

- **Where the type is**, for a rule that rests on parametricity: each parameter, the result, the
  bounds, a closure's parameters and result; by value, `&`, `&mut`, in a `Cell`, an `Option`, a
  tuple, an array.
- **What the inheriting item may write differently**, for a rule that copies a contract or a
  body: `mut` parameters, other names, overridden defaults, extra bounds; own, generic and
  blanket impls; generic and concrete callers.
- **Whose body runs**: the method's own, the trait's default, a derived impl, a built-in one
  (ints, tuples, arrays, refs, closures), another package's. One function decides it, mono's
  `target`: assert there that nothing it picks escapes the rule.
- **The impl's header**: concrete, `W<T>`, `&'a T`, a tuple, an array with a const parameter,
  nested. And how the other trait's impl is given: an instance, a conditional blanket, derived,
  built in, none, another package's.
- **How the callee says it**: inferred, a written `with`, a written parameter type.
- **When it's learned**: under a path's condition, then read on the other branch, after the join,
  in the next iteration, in a closure's body, on a branch never taken. A new table in `Walk`
  says in its comment whether it's the path's own, and why it's sound if not.
- **What names a place**: a temporary or a capture, read after its variable is bound again.
- **What a generic type does with its parameter**: owns it, or holds it through a reference, a
  `Cell`, a slice, a `Ptr`, or a type of its own that does. A rule that goes by the types it meets
  misses a reference in the fields of one whose impl is written: step 138's families had each own
  what it held, and an `==` that went round a ring of references for ever said it `ends`, in safe
  code, until its lemma was read again before the merge.
- **How it's called**: by name, by an operator (`==`, but `<` too), a drop, a `?`, a `for`; in a
  generic function, and of a type it knows. Step 138's check of what a body calls had `==` and
  not `<`, and its families called everything through a `T`.
- **Where it's written**: in a function, and in a closure that captures two variables, so it
  has lifetimes of its own. Every closure's lifetimes were named alike, the borrow checker goes
  by the names, and no test nested one: from 0.8.0 to 0.145.0 what a closure in a closure needed
  of its own was asked of the outer one's (0.145.1, L3 of `docs/06c-closures.md`).

What to ask, and of what:

- "What does a value of this type hold?" asks `Type::inline` of each kind of type the walk has
  nothing of its own to say of, never `_ => false`: five walks that ended so forgot arrays, or tuples
  too, and one was a use after free in safe code from 0.35.0 to 0.152.1. A rule about a value is also
  a `Rule` of `tests/generated/holders.rs`, which asks it of one in each thing that can hold it.
- "Where is this expression?" asks `Builder::lent` wherever the checker wants a type of it, never
  `Builder::place`, which is where it is before it's used as another. `&x`, a `let`'s pattern and the
  right side of `==` asked `place`, two of them holes in safe code from 0.60.0 or before to 0.152.4
  (`docs/05-ownership.md`, "Used as another").
- "May this bound hold at some instance?" asks `traits::refuted`, which unifies, never `select`,
  which matches.
- "Does this set of effects have this one?" asks `missing_effects`, never
  `effect_items().contains`.
- "What type is this in a copy?" asks `Cx::concrete` of whatever the checker worked out, a closure's
  fields and signature too (`Cx::closure_fields`), never what's in `Info` as it stands: it may name
  what only the original has, an `I::Item`, an opaque type, a const's length. Closures' captures
  did, and stopped `t build` from 0.60.0 or before to 0.154.0.
- A cap on depth or size cuts to *unknown*. See what each does when it's hit.
- Mono decides everything the checker leaves undecided: try each such answer at a concrete type.
- An effect in a bound is an upper bound, not an equality: try a claim that "commutes with
  substitution" at a type parameter whose bound is only that.
- Oracles catch the checker and a run disagreeing, not a rule that both have wrong. Write the
  same thing two ways that should be equal (`c` and `c + 0`, moved and copied) and compare.
- For concurrent code, ask what each thread's death does to the one that waits for it.
  And run it in orders drawn at random, `interp::run_shuffled` (`tests/generated/waiting.rs`),
  where a missed wake is a deadlock that's found, in a program where no later wake makes up for it:
  a queue's last `wake_all` hid every `wake_one` that was missed (0.149.0).

And the traps in probing itself:

- `t run` runs natively, with no oracle: probe with `t run --interp`.
- Write probes as `fn main() with {}`. With no `with` its effects are inferred, so an unproved
  `/` or `-` makes it `panic` and looks like a hole.
- Look for `error` anywhere in the output, not `^type error`: a syntax error looks like a program
  that was accepted.
- `cargo test` takes its filters after `--`. Check that the output says "test result", or a
  mutation survives because nothing ran. Use `--no-fail-fast`.
- A "must stay refused" test is worth keeping once the naive variant has been built and seen to
  accept it. A mutation that's caught may be caught by something else: read which test, and why.
- Never `git checkout <file>` to drop instrumentation from a file that holds real changes, or
  copy files into a worktree while a mutation script runs there. Rebuild after restoring a file,
  before trusting `target/release/t`.

## The process, at each retrospective

A retrospective is open to any idea first (the owner, 22 Dec 2026): what's going wrong, what are we
avoiding, and does the work keep to the Decisions above? A specific check is below only if it has
earned its place by catching something, and goes when it stops.

Each retrospective looks at how the work goes as well as at the design: CI's times
(`scripts/ci_times.py` for the trend of the test jobs, `scripts/ci_times.py RUN_ID` for where
one run's time went), how long the last few pull requests waited and how many rounds of CI
they took, and what CI caught that a local run didn't. A change or two comes of it, each
landing here, in forge or on the backlog.

Each also runs `scripts/mutants.py`, the `t` of the release before its first step against the
branch's, on some tens of thousands of mutants of the tests' programs, and reads what it keeps:
retrospective 27's found a stack that ran out and a hole since 0.8.0, neither in its steps,
where fifty probes written for the steps found neither. `scripts/shrink.py` makes one small.

And `scripts/tokens.py`, whose mutants are of a few tokens, `f` where `f()` was, a closure where a
value was: `examples/bulk.rs` checks 60,000 of them in one process in half a minute, on 32 cores, and
says which stop `t check`, `t build` or `t fmt`, or never end. The release's `t` beside it says which
programs a change lost. They found a hole since 0.35.0 (0.152.5) and every crash of 0.154.2.
