[← Backlog](../BACKLOG.md)

# T's book: which shape?

The book is the way into T for someone new, and what most people will see of it. Its first
edition ([the plan](book.md)) waits on one choice: what a chapter is. Here are three answers,
each with its outline and a sample chapter.

The three samples cover the same ground, the first index a program has to prove, by counting
letters, so they can be read side by side:

- [a program](book-approach/program.md), chapter 2 of the first;
- [a refusal](book-approach/refusal.md), chapter 4 of the second;
- [a promise](book-approach/promise.md), chapter 3 of the third.

Every listing in them went through `tests/docs.rs` on 0.145.0, and each message is what that `t`
prints. The sizes below are guesses from the samples; for scale, the reference is 900 lines.

## Whichever is chosen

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

## A program a chapter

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

## A refusal a chapter

The table of contents is what `t` says. Each chapter is one message, as printed: the smallest
program that gets it, why T asks, how to read the message, the ways to answer, and which to
choose. It's the book to open with an error on the screen, and the one only T could have: what's
T's own is the checker refusing and the programmer saying what they know.

Its reader reads Rust. The first chapter reads one whole program and says what in it isn't
Rust's, and nothing teaches syntax.

1. A program, whole: sixty lines read from top to bottom.
2. "cannot infer the type of this integer": integers say how big they are, and never wrap.
3. "`+` may panic, but `f` doesn't say `with panic`": effects, worked out and said; prove it, say
   it, or handle it.
4. "can't prove `i < self.len()`": indexes, and where facts come from.
5. "can't prove `d > 0` for argument `d` of `f`": conditions in signatures, and types that keep
   them.
6. "facts from before this loop are not assumed for every iteration": what a loop keeps, what the
   checker guesses, `invariant`.
7. "`t` is never used up, and its type, `Ticket`, isn't `Discard`": values that must be used up.
8. "use of moved value" and "cannot borrow": owning and lending, where T is Rust and where it
   isn't.
9. "`?` can't return early here": errors as values, one kind of error to a function.
10. "`push` may allocate, but `f` doesn't say `with alloc`": `alloc`, and what an exported
    function must say.
11. "`abs` is unsafe, but it isn't in an `unsafe` block": what's taken on trust.
12. What it can't prove: three unknowns multiplied, "for every", whether a function ends; proofs
    about numbers, out to that edge.

About 2,300 lines: half the first, and the soonest done. It leaves out whoever doesn't read
Rust, and it teaches answering the checker more than writing a program: its listings are ten
lines, not a hundred. It's also the most exposed to T's steps. The chapters on true refusals are
safe, but 6 and 12 are about what the checker can't do yet, which is what steps change:
t-aoc26's count in a `for` was refused at 0.119.0, explained by its message at 0.125.0 and
accepted at 0.131.0.

## A promise a chapter

The book follows one line of a program, a function's first. T's bet is that a signature can say
everything a caller needs, and each chapter adds one more thing it can say and shows what the
checker does with it. The examples are small and the argument is whole: by the end the reader
knows why T is built as it is, which is what T was built to find out.

Its reader comes for the ideas, and reads code. It suits who wants to know what refinements and
effects are for more than who wants to write a grep.

1. `fn`: what a type says, and what it leaves out.
2. `with`: what a call may do.
3. `{ x: T | p }`: what must be true.
4. A function is a proof: numbers, and the checker's edge.
5. `#[measure]`: lengths, indexes, and types that keep a promise.
6. `invariant` and `ensures`: what stays true in a loop, and what a call leaves behind.
7. `&`, `&mut`, and neither: who has it.
8. `Discard`: what must be used up.
9. `Os`: what a function can reach.
10. `<T: Bound>`: what the caller chooses, and what follows from knowing nothing of `T`.
11. `unsafe` and `export`: what's taken on trust, and what's promised to strangers.
12. A program, whole: every promise in one listing.

About 2,600 lines. It ages best, as the ideas move least. But it's a feature a chapter under
another name, which the plan set out to avoid: its reader can't read a file until chapter 9,
and meets nothing the size of a real program until the last. Asked for three programs, that
reader has the most left to work out alone.

## Options

Choose one.

1. **A program a chapter.** Ten programs, each built from a first try to the whole listing and
   each there for one of T's ideas, with the checker's refusals where the first try was wrong.
   For anyone who programs. The longest, about 4,500 lines.
2. **A refusal a chapter.** Twelve of `t`'s messages, each with why it's asked and how to
   answer it. For who reads Rust. About 2,300 lines, the soonest done, and the most exposed to
   T's steps.
3. **A promise a chapter.** Twelve things a signature can say, from `fn` to `export`. For who
   comes for the ideas. About 2,600 lines, the steadiest, and the furthest from writing
   programs.

## Pick

1: it's the one a reader can write programs from, which is what the edition is tested by, and
what t-aoc26's log asked for in its own words, three times: a documented example of counting by
key, of keeping a grid's width, of stepping through a slice. It's K&R's shape and not the Rust
book's. Its refusals are a program's real mistakes, so it doesn't break as the checker learns,
where the second's subject is what the steps change. It costs about twice the second. And it
keeps the best of the other two: the second's way in from a message is its appendix, each
message with the section that answers it, and the third's line of argument is its order, a
program for each promise.
