[← Backlog](../BACKLOG.md)

# T's book

The owner's idea, 18 Dec: a book that teaches T, beside the reference, of an approach of our own
rather than the Rust book's. How it changes was decided on 19 Dec (`CLAUDE.md`, Decisions).

## What there is

- `docs/reference.md` is the language as it is: about 900 lines, and `tests/docs.rs` checks every
  `rust` block in it, as in the README and the design notes, on every pull request. It changes with
  every step.
- The 148 design notes, `docs/NN-*.md`, say how each rule came to be, so a rule as it stands is
  spread across the steps that changed it: what's known of a loop's count across 92, 117 and 123.
  Nobody learns T from them.
- Nothing is a way in for someone new. The README is the install and the roadmap.
- t-aoc26's `FRICTION.md` is an agent's 537 lines of learning T from nothing, puzzle by puzzle:
  the best list there is of what a book has to explain. Each program's `FRICTION.md` adds to it.

## Two speeds

- The reference changes with each feature, in its step's pull request, as now.
- The book changes in editions, each a `Deep:` item that reads it whole and revises it in one
  voice. Patched by every step, it would become a second reference: each step adds its
  feature's paragraph, and nobody keeps the path through it or what it leaves out.
- Between editions its code is checked on every pull request, so it's never wrong, only out of
  date. A step that breaks an example makes the smallest fix that passes. A step that makes a
  passage out of date (a workaround it makes needless, a better way to write it) adds a line to
  `book/NEXT.md`, what the next edition takes in. Each retrospective reads that, and puts the
  next edition on Now when it has grown or something central has moved.
- Day 3 of t-aoc26 is the case for the list: "write this invariant" kept compiling after 0.131.0
  made it needless, and no test would have said so.

## Its approach: a program a chapter

The owner's choice, 22 Dec 2026, over a refusal a chapter and a promise a chapter (#293 has their
outlines and samples).

Kernighan and Ritchie's way, which a language that's "Like C, but a different letter" might as
well take. Each chapter builds one small program that runs, from a first try to the whole
listing, and T's features arrive when the program needs them. The checker's refusals come where
the first try was wrong, as `t` prints them. Each program is there for one of T's ideas, said in
the chapter's first lines, and each chapter ends with exercises.

Its reader has programmed, in anything. Rust isn't assumed: owning and lending get a chapter,
not five, and the reference has the rest.

1. **A table of powers.** Powers of two until they stop fitting. There for integers that say
   how big they are, arithmetic that's right or stops, and `with`. Brings `main` and its `Os`,
   `let`, `for`, functions, format strings.
2. **Counting letters.** A bar for each letter of a text. There for an index that's proved, and
   facts that come from the program. Brings arrays, `char`, `String` and `&str`, standard input.
3. **Word frequencies.** The commonest words of a text. There for owning and lending. Brings
   `List`, `Map`, `Option`, `match`, iterators.
4. **A calculator.** `2 * (3 + 4)`, a line at a time, and what's wrong with a line that's wrong.
   There for errors as values, with an `eval` that says `with {}`: no input stops it. Brings
   enums, `Result`, `?`, `Display`.
5. **Life.** Conway's, on a torus. There for a type that keeps a promise, its cells as many as
   its width times its height, and signatures that ask and give. Brings structs, methods,
   measures, modules in files, tests, transcripts.
6. **Search and sort.** A binary search and an insertion sort. There for loops: what the checker
   keeps for itself, and when it needs an `invariant`. Brings generics and `Ord`.
7. **Proofs about numbers.** No program: functions that are theorems. There for what a refinement
   is at its plainest, and where the checker stops.
8. **A grep.** The lines of files that match. There for a program that reaches only what `main`
   hands it. Brings arguments, files, an exit status, traits, closures.
9. **Many hands.** The same, a thread for each file. There for values that must be used up, as a
   thread's handle is. Brings threads, `Mutex`, `Send`.
10. **Under the floor.** A buffer of the program's own over raw memory, and a call into C. There
    for `unsafe`, what's taken on trust, and `export`, what's promised to strangers. Brings
    packages.

Appendices: From Rust; "What `t` said", each message in the book with the section that answers
it; the commands.

About 4,500 lines, and ten programs of 40 to 150 lines: the most to write, two or three
sessions where the others are one or two, and the most to read through at each edition. It ages
a program at a time. A program that still runs is still right, and a step that makes one
shorter adds a line to `book/NEXT.md`.

And whatever the shape:

- It's in `book/`, on the site, and `tests/docs.rs` reads it: a listing runs and prints its
  `// expect:` lines, and one shown for its refusal is refused with its `// error:`.
- The refusals it shows are true ones, where the program as written could go wrong: an index
  that may be out of range, a count that may overflow. No step makes those pass, so the book
  doesn't break as the checker learns. What the checker can't prove though it's true is kept to
  one chapter, about its limits.
- Proofs about numbers are a chapter: Gauss's sum, the odd numbers' sum, a square root, and
  where it stops.
- An appendix, "From Rust", says what's the same and what isn't, in a table.
- It says what it leaves out, and where the reference has it: the floats' math, C, the GPU, bare
  metal, laws.
- A reader with only the book writes three programs before the edition is done, as the plan
  has it.

The ideas it came from:

- Working with the checker. What's T's own is the checker refusing and the programmer saying
  what they know. A section shows the code it refuses, the error as `t` prints it and the fix:
  `rust,error` blocks with `// error:` are checked, so the book's errors can't go stale.
- Whole programs, not a feature a chapter: each chapter a small program that runs, its output
  in `// expect:` comments, checked.
- Tested on readers: a fresh agent given only the book writes a few programs, and its friction
  is the edition's review. t-aoc26 has done that by accident.
- Proofs about numbers, a chapter or an appendix (the owner's idea, 20 Dec: something like Lean's
  mathlib, far smaller, to try what the checker can prove and as a way into refinements): a theorem
  is a function whose result's refinement is the claim, and recursion is induction. On 0.144.0,
  Gauss's sum, the odd numbers' sum `n * n`, `(a + b) * (a + b)` and an integer square root, `r * r
  <= n && n < (r + 1) * (r + 1)`, check. The sum of cubes is refused (three unknowns multiplied),
  "`d` divides `a`" can't be said (`%` only by a constant), nor can "for every" or "there is". And
  nothing checks that a function ends: `fn f(n: u64) -> { r: u64 | r < n && r > n } { f(n) }`
  checks, so a theorem holds only if its recursion gets smaller, which the reader checks. Where it
  stops is the chapter's end: T's types are claims about a program's numbers, not a proof
  assistant's.

## Order

1. The first edition, in `book/`, on the site (`scripts/site.py` writes its `SUMMARY.md`), and
   read by `tests/docs.rs`. Its chapter 2 is there, `book/02-counting-letters.md`, the shape's
   sample: neither reads it yet.
2. Tested on a reader: a session with only the book, and no T in its context, writes three small
   programs. What it trips on is fixed before the edition is done.
3. "Two speeds" goes in `CLAUDE.md` as a section of its own, and `book/NEXT.md` starts empty.

## Found, writing the samples

On 0.145.0, for the edition:

- A refusal the book shows is a true one, where the program as written could go wrong. One
  that's the checker's limit is one a step may make pass, and then the smallest fix that passes
  isn't small: the passage's point is gone. Those are kept to the chapter about limits.
- What someone new is refused first, in the order this session met them: an integer with no type; a
  `String` where a `&str` is wanted (`tally(&text)` is "expected `str`, found `String`", and
  "`String` has no method `chars`": both want `as_str()`, and neither message says so); an index
  not proved. Arithmetic isn't among them: a function that says no `with` has `panic` worked out
  for it, so nothing is refused until it says `with {}`. `#![warn(implicit_panics)]` lists what
  wasn't proved, which is how a reader asks.
- A count in an array's slot, `counts[i] += 1`, is proved at no width, though one in a variable
  of a `for` over `chars()` is, as a `usize`. At `u32` it's a true refusal on a 64-bit machine;
  at `u64` it would be the checker's limit.
- With `with {}` and no `invariant` written, these check: a binary search with `(lo + hi) / 2`,
  as two lengths' sum fits and the loop's bounds are guessed; an insertion sort by `swap`. The
  index of the largest value, `at = i` under a test, needs `invariant at < s.len()`, and its
  first try also reads `s[0]` of an empty slice: a loop chapter's example.
- A message shown whole isn't checked whole: `// error:` matches its first line, and the `text`
  block under it nothing, so its notes can go stale unseen. The edition wants `tests/docs.rs` to
  compare a `text` block that follows a refused listing with what `t check` prints for it.
- `rust,fragment` is parsed and formatted, not checked; a declaration quoted from core, with no
  body, is `rust,module` inside its `impl`.
- "known here" leaves out what a `for` over a range knows (Later has it): of `for i in
  0..=s.len()` it doesn't show `i <= s.len()`, so the note doesn't point at an off-by-one.
- The sample chapters are 190 to 310 lines. Exercises, as K&R's, cost little; their answers could
  be programs under `book/`, tested as any.

It's run on the model agents gives `Deep:` (agents' Now, "Deep and Light items"). A session that
reaches it on another says so: on the PC it asks the owner to switch with `/model`, and the
runner's goes on with the next item.
