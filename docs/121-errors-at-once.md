# Step 121: checking at once up to the first error

Code: `Checker::replay` (`src/check/parallel.rs`), which now stops at the
first body that doesn't check, as checking one at a time does, and goes
on past a failed proof; `Checker::take_in`, what it takes in of each body;
`Checker::body_effects` (`src/check/effects.rs`), which says which of its
warnings a failed proof before it hides (`unless_failed`); and
`Checker::finish_notes` (`src/check/info.rs`).

Step 119 checked a package's bodies at once, but a program with an error
one at a time: it checked it at once up to the error, then again from the
start, one body at a time. And an editor checks programs with errors more
often than not. Now a program with an error is checked at once too, as
far as one at a time would go. `t check` of t-fmt with an error (best of
5, a Ryzen 9 7950X of 16 cores):

TABLE

## What one at a time does with an error

Checking the bodies one at a time, in the order of step 119, stops at the
first that doesn't check: what was said of the bodies before it, and of it
before its error, is said, then the error, and the bodies after it aren't
checked. So does working out a group's effects, which can fail: a call in
a group of functions that call each other can have an effect that a bound
or a coercion of the group's can't, which is only known once the group's
effects are.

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
  error. Each thread finishes the body it's checking, and stops.
- At a group whose effects can't be worked out, it stops with that error.
- At a failed proof, it goes on. Of each body after it in the order, it
  drops the warnings that a failed proof hides: the thread that checked
  the body didn't know whether one before it had failed, and says which
  they are (`Checker::unless_failed`).

It checks them one at a time only if a body takes ids from the counter,
as before (`Checker::own_body`), which no body of the tests does.

## What saying why reads

Lemma P1 says what checking a body reads of what the package's other
bodies do. A body that doesn't check was checked one at a time, so what
saying why reads wasn't in it. It reads one thing more:

6. of a function it calls whose effects are inferred, why it has each of
   them, the call in it that has it, and why that does, and so on
   (`witnesses`): an error that a body has an effect it doesn't say names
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
finds of each body it checks in its copy of the checker, taken in at the
end. But a thread may have checked bodies after the error in the order,
and what it found of each is mixed with what it found of the others. So
of a program with an error, what's kept by key is what the replay checked
itself, the measures', consts' and opaque types' bodies, not what the
threads did. One at a time keeps it of each body before the error.

Nothing reads it of a program that doesn't check, which is never lowered:
an editor reads the notes, which are the same, as are the warnings and the
errors. D1 of step 119 said the same of everything, so that one way could
be tested against the other with nothing to explain away. Now it's the
same of all that's said, and of everything of a program that checks; of
one that doesn't, what's kept by key at once is a part of what's kept one
at a time.

## Notes of a body that doesn't check

A body that doesn't check stops before all its types are known: a note of
a call in it may have a type argument that nothing fixed. Its type
variable's number, the checker's, hangs on what was checked before the
body, so a thread that had checked one more body gave it another number.
A note outlives its body's variables, and an editor shows each as `_`. So
`finish_notes` now numbers what's still not known of a body that doesn't
check by where it's first noted: the same, whatever was checked before.

## Tests

`programs_check_the_same_every_way` checks every program of `tests/t`
one body at a time and at once, by turns on three threads and on one that
takes them last first. It now fails if checking at once falls back to
one at a time for any program, those with errors too, and compares, of
one with an error, all that's said and the notes, and that what's kept
by key at once is all kept one at a time. Of the 3,196 programs, NUMBER
have an error.

`err_proof_hides_unused_effects_after.t` is new: a failed proof in a body
before another in the order, which doesn't call it, hides that the other
says `with panic` and can't panic. Checked last first, the other is
checked before the proof fails.

MUTATIONS

## What it doesn't do

- **Stop a body being checked.** Once the replay has the error, each
  thread finishes the body it's on: the program's slowest bodies decide
  how long that takes, up to SLOWEST in t-fmt.
- **Keep what's kept by key**, of a program with an error, of the bodies
  the threads checked before it.

## Decisions

- **D1 (Claude's): what's kept by key of a program with an error, a part.**
  Keeping it of each body before the error, and only of those, needs what
  each thread found of each body apart: a log of what each body adds to
  each of the 45 maps it adds to, or maps that keep the order things are
  added in. Or the bodies before the error checked again, at once, which
  takes twice as long. Neither is worth it for what nothing reads.
- **D2 (Claude's): a failed proof's warnings dropped by the replay.** The
  threads could be told that a proof failed, and not say them; but a body
  checked before it was told would still have said them, so the replay
  has to drop them anyway, and then telling the threads saves nothing.
- **D3 (Claude's): what's not known renumbered, in notes.** Each body's
  type variables could be numbered from the same place instead, dropping
  each body's when it's checked. But a measure's body keeps what's known
  of its nodes for the bodies after it, which read it, and the replay
  sends that to the threads in an order of its own.

## Exercises

1. Two bodies of one group: the first fails a proof, the second has a
   type error. What's said, one at a time? At once, if the second is
   checked first?
2. Why does the replay take in the warnings of the body that doesn't
   check, which come before its error, but not the warnings of the
   bodies of its group after it, which a thread may have checked?
3. Write a program whose error, checked at once without `witnesses` sent
   to the threads, would say less than one at a time.

## Reading

- Jefferson, *Virtual time* (TOPLAS, 1985): processes run ahead
  optimistically and roll back what turns out to be wrong. The replay
  rolls back nothing: what's after the error it doesn't take in.
- Steffan and Mowry, *The potential for using thread-level data
  speculation to facilitate automatic parallelization* (HPCA, 1998):
  threads run a loop's iterations ahead of the ones before them, and
  their writes are kept apart until those commit, which is what D1 would
  need for what's kept by key.
