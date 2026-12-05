# Step 121: checking at once up to the first error

Code: `Checker::replay` (`src/check/parallel.rs`), which now stops at the
first body that doesn't check, as checking one at a time does, and goes
on past a failed proof; `Checker::take_in`, what it takes in of each body;
`Checker::body_effects` (`src/check/effects.rs`), which says which of its
warnings a failed proof before it hides (`unless_failed`); and
`Checker::finish_notes` and `Checker::type_notes` (`src/check/info.rs`).

Step 119 checked a package's bodies at once, but a program with an error
one at a time: it checked it at once up to the error, then again from the
start, one body at a time. And an editor checks programs with errors more
often than not. Now a program with an error is checked at once too, as
far as one at a time would go. `t check` of t-fmt, best of 7, on a Ryzen 9
7950X of 16 cores:

| t-fmt | 0.128.0 | 0.129.0 |
|---|---|---|
| as it is, which checks | 1.48 s | 1.44 s |
| a type error in a function nothing else calls first | 0.43 s | 0.35 s |
| a type error in its parser | 4.10 s | 0.90 s |
| a proof that fails in its parser | 7.87 s | 1.39 s |
| a type error in `main` | 7.83 s | 1.35 s |

What's said is the same as before, to the byte, and it takes as much
memory, about 400 MB.

## What one at a time does with an error

Checking the bodies one at a time, in the order of step 119, stops at the
first that doesn't check: what was said of the bodies before it, and of it
before its error, is said, then the error, and the bodies after it aren't
checked. Working out a group's effects stops it too, when it fails: a
call in a group of functions that call each other can have an effect
that a bound or a coercion in the group can't, which is only known once
the group's effects are.

A failed proof doesn't stop it. It's an error, and said, but checking goes
on as if the proof hadn't failed, so that every proof that fails is said
at once. The bodies after it in the order are checked knowing that one
failed (5 of lemma P1 of step 119): a function's effects that nothing in
it has aren't warned of, as what's left to panic, say, may be what follows
from what failed.

## At once

The replay already goes through the bodies in that order, taking in what
each thread found of each. Now:

- At a body that doesn't check, it takes in what's in order of it, its
  warnings, notes and failed proofs before its error, and stops with the
  error. No body after it in the order is given to a thread from when a
  thread finds that it doesn't check, as nothing would be taken in of
  it; each thread finishes the body it's on, and stops.
- At a group whose effects can't be worked out, it stops with that error.
- At a failed proof, it goes on. Of each body after it in the order, it
  drops the warnings that a failed proof hides: the thread that checked
  the body didn't know whether one before it had failed, and says which
  they are (`Checker::unless_failed`).

It checks them one at a time only if a body takes ids from the counter,
as before (`Checker::own_body`), which no body of the tests does.

## A body that doesn't check stops halfway

A body that doesn't check stops where its error is, and leaves the
checker as it was there: its scopes, the closures it was in, the bounds
in scope. Checking one at a time, nothing is checked after it. A thread
goes on to the next body it's given, which may come before it in the
order, and which then started from where the other stopped. Three
programs of the tests then said another error at once, as `this closure
is only FnMut` became `call may panic`. The fallback of step 119 threw
that away with the rest.

So a thread whose body doesn't check is sent a copy of the base, with
every update sent so far, and goes on from that (`Job::Afresh`). What it
kept of the bodies it checked before is lost with its copy, and is never
needed: the program has an error, so nothing the threads kept by key is
taken in (below).

## What saying why reads

Lemma P1 says what checking a body reads of what the package's other
bodies do. A body that didn't check was checked again one at a time, so
what saying why reads wasn't in it. It reads one thing more:

6. of a function it calls whose effects are inferred, why it has each of
   them: the call in it that has it, and why that does, and so on
   (`witnesses`). An error that a body has an effect it doesn't say names
   each call on the way, in its notes.

They're worked out with the group's effects, and now sent with them to
every thread (`Update::Solved`).

The error of a group whose effects can't be worked out is made by the
replay, which hadn't what it reads of the group's bodies: why each
operator that may panic wasn't proved not to (`proof_failures`, by the
operator's span), which the error's notes say. Each body's are now sent
with what's in order of it, and taken in as it is. No other body's
checking reads them: each is at an operator of the body's own.

## What's kept of a program with an error

What a body's checking finds by key, by its nodes, closures or symbol,
is for lowering the program: the types of its expressions, its MIR, the
type arguments of each use of something generic. A thread keeps what it
finds of each body it checks in its copy of the checker, which is taken
in at the end. But a thread may have checked bodies after the error in
the order, and what it found of each is mixed with what it found of the
others. So of a program with an error, what's kept by key is what the
replay checked itself, the measures', consts' and opaque types' bodies,
and none of what the threads did. One at a time keeps it of each body
before the error.

Nothing reads it of a program that doesn't check, which is never lowered:
an editor reads the notes, which are the same, as are the warnings and the
errors. D1 of step 119 said the same of everything, so that one way could
be tested against the other with nothing to explain away. Now it's the
same of all that's said, and of everything of a program that checks; of
one that doesn't, what's kept by key at once is a part of what's kept one
at a time.

## What an editor's notes found

A body that doesn't check stops before all its types are known: a note of
a call in it may have a type argument that nothing fixed. Its type
variable's number, the checker's, hangs on what was checked before the
body, so a thread that had checked one more body gave it another. A note
outlives its body's variables, and an editor shows each as `_`. So
`finish_notes` now numbers what's still not known of a body that doesn't
check by where it's first noted: the same, whatever was checked before.

The notes of types written in signatures are made after the bodies, even
past an error, and a type such as `W::Error` is resolved with the bounds
in scope. Nothing put them in scope: those there were the last body's,
and after an error, the body that didn't check. So `Result<(), W::Error>`
in `fn greet<W: Write>(w: &mut W)` had its type in the notes of a
program with an error in `greet`, and none in those of a program that
checks, where an editor's hover showed nothing of it. Each function's
written types are now resolved with its bounds, as in its signature,
and the types' and impls' with none, whatever was checked last.

## Tests

`programs_check_the_same_every_way` checks every program of `tests/t`
one body at a time and at once, by turns on three threads and on one that
takes them last first. It now fails if checking at once falls back to
one at a time for any program, those with an error too, which most of
them have. Of one that has an error, it compares all that's said,
and the notes, and checks that what's kept by key at once is all kept
one at a time too.

New programs: `err_proof_hides_unused_effects_after.t`, a failed proof in
a body before another in the order, which doesn't call it, hiding that
the other says `with panic` and can't panic, as a thread checks the other
while the proof fails, or before; and `err_effect_deferred_proof_failure.t`,
an error made once a group's effects are worked out, which says why a
proof in a body of the group failed. And a test of an editor,
`hovers_show_types_written_with_their_functions_bounds`, of `greet`'s
`Result<(), W::Error>`.

Breaking each part fails them:

| Broken | What fails |
|---|---|
| the warnings a failed proof hides kept | two programs, one of them new |
| why what a body calls has its effects not sent | five programs |
| why a proof failed not sent with a body | the new program of a group's error |
| no fresh copy after a body that doesn't check | five programs |
| what's not known in a note left as numbered | six programs |
| a body that doesn't check stops before it's taken in | 1,007 programs |
| a function's written types resolved with no bounds | the test of an editor |

## What it doesn't do

- **Stop a body being checked.** Once the replay has the error, each
  thread finishes the body it's on: the program's slowest bodies decide
  how long that takes, up to 0.7 s in t-fmt (`parser::items::impl_decl`,
  at step 119).
- **Keep what's kept by key**, of a program with an error, of the bodies
  the threads checked before it.

## Decisions

- **D1 (Claude's): of a program with an error, a part of what's kept by
  key.** Keeping it of each body before the error, and only of those,
  needs what each thread found of each body apart: a log of what each
  body adds to each of the forty or so maps bodies add to, or maps that
  keep the order things are added in. Or the bodies before the error
  checked again, at once, which takes twice as long. Neither is worth it
  for what nothing reads.
- **D2 (Claude's): a failed proof's warnings dropped by the replay.** The
  threads could be told that a proof failed, and not say them; but a body
  checked before it was told would still have said them, so the replay
  has to drop them anyway, and then telling the threads saves nothing.
- **D3 (Claude's): what's not known renumbered, in a note.** Each body's
  type variables could be numbered from the same place instead, dropping
  each body's once it's checked. But a measure's body keeps what's known
  of its nodes for the bodies after it, which read it through its
  variables, and a thread learns of a measure's body when it's sent,
  between bodies the replay checks in another order.
- **D4 (Claude's): a thread goes on afresh after a body that doesn't
  check.** Rather than putting back by hand what a body leaves halfway:
  that's every stack and scope the checker keeps, and one left out
  shows only when a body after the error is checked on the same thread.

## Exercises

1. Two bodies of one group: the first fails a proof, the second has a
   type error. What's said, one at a time? At once, if the second is
   checked first?
2. Why does the replay take in the warnings of the body that doesn't
   check, which come before its error, but not those of the bodies of its
   group after it, which a thread may have checked?
3. Write a program whose error, checked at once without `witnesses` sent
   to the threads, would say less than one at a time.
4. Why is it enough to send a thread that goes on afresh the updates sent
   so far, and not those sent after? Which order does it learn them in?

## Reading

- Jefferson, *Virtual time* (TOPLAS, 1985): processes run ahead
  optimistically and roll back what turns out to be wrong. The replay
  rolls back nothing: what's after the error it doesn't take in, and a
  thread whose body stopped halfway starts again from a copy.
- Steffan and Mowry, *The potential for using thread-level data
  speculation to facilitate automatic parallelization* (HPCA, 1998):
  threads run a loop's iterations ahead of the ones before them, and
  their writes are kept apart until those commit, which is what D1 would
  need for what's kept by key.
