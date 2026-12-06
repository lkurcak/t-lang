# Step 119: checking bodies at once

Code: `src/check/parallel.rs` (`Checker::bodies_at_once`, the replay, the
threads' work and what's taken in from them), `Checker::bodies`
(`src/check.rs`), which checks a package's bodies at once if they're worth
it and one at a time otherwise, `infer::body_groups` (`src/check/infer.rs`),
the order both go in, and `Checker::own_body`, which gives each body ids of
its own for the nodes it makes up.

`t check` of t-fmt, 9,600 lines, took 6.4 s, all but a few tenths of it
checking function bodies: typing them, borrow checking them and proving
what they say. And `t run`, `t build` and `t test` check the libraries'
bodies in full, which took 1.1 s of every one, from 0.70 s at 0.110.0
(retrospective 25). A body's checking reads the signatures of
what it calls, not their bodies, so most of that can be done at once, on
as many threads as the machine has. Now (best of 7, a Ryzen 9 7950X of 16
cores):

| | 0.126.1 | 0.127.0 |
|---|---|---|
| `t check` of `fn main() {}` | 0.14 s | 0.14 s |
| `t check` of t-chess | 0.42 s | 0.40 s |
| `t check` of t-fmt | 6.4 s | 1.5 s |
| `t build --emit-c` of `fn main() {}` | 1.10 s | 0.50 s |
| `t build --emit-c` of t-fmt | 7.6 s | 2.0 s |

Each thread has a copy of the checker, so it takes more memory: t-fmt's
check 411 MB at most, from 159, and a build of `fn main() {}` 191, from
133.

What's found is the same, to the order of the warnings and the editor's
notes, whichever way the bodies are checked, and whatever thread checks
which: a test checks every program of the tests both ways and compares all
of it.

## The order

A package's bodies were already checked in an order, `body_groups`: each
group of functions that call each other, as far as their names say before
a body is typed (docs/24-visibility.md), of those whose effects are
inferred, after the groups it calls, so that what's inferred of a callee
is known where its callers are checked. A const comes before what
names it too, as the logic learns its value; and now so does a function
that returns an opaque type, whose body says what the type stands for,
which the borrow checker of a caller looks through. Of the groups that can
go next, a measure's goes first, as what the logic knows of a measure is
its body; then a const's; then the first the search for groups found.
That search goes from each function to what it calls, so a function's
callees come just before it. It went to them in a hash set's order, so
the order changed from run to run, and with it the order of the notes an
editor reads, and which of two failed proofs was said first. It goes to
them in the order they're written now.

Checking one at a time is that order. Checking at once keeps it: what's
found is put together as if the bodies had been checked in it.

## What one body's checking reads of another's

Lemma P1: checking a body reads, of what the package's other bodies do,
only

1. the effects inferred of the functions it calls, which are worked out
   once the bodies of their group are checked (`solve_group`);
2. what checking a measure's body learned: its body's types, which the
   logic reads where the measure is used (`refine::measure_term`);
3. a const's value, as the logic knows it;
4. what an opaque type a function returns stands for, and the closures in
   it, which its body says;
5. whether a proof has failed: after one, a function's effects that
   nothing in it has aren't warned of, as what's left may follow from it.

Everything else it reads is what the passes before the bodies left (the
package's items and signatures, and its dependencies, the libraries
among them), or its own: what it's found so far of itself, kept by its
nodes, its closures or its symbol, and its type variables, which no other
body's types have in them (a type kept for later, as the type of a
measure's receiver now is, is worked out once the body is checked). What
it adds is of the same kinds, keyed by its own nodes, closures and symbol,
or put at the end of a list: the warnings, the notes, failed proofs, and
the uses of effects that wait for a group's to be inferred.

Each of 1 to 4 is of a group that comes before the body's in the order,
or is the body's own group's: so checked in that order, a body sees all
it reads, and what it finds doesn't depend on what else was checked, or
how. For 1, that's the order having every function a name in the body is
found to be, though it's made before the body is typed (`infer::calls`,
docs/24-visibility.md): once the bodies are checked, a debug build
asserts that each function a body named, of those whose effects are
inferred, was in its group or one it waited for. It's how the bodies were checked one at a time before, and it's what
makes checking them at once the same.

## Checking at once

`bodies_at_once` copies the checker as it is before the bodies, *the
base*, once for each thread. A thread checks the bodies it's given against
its copy, and sends back what each found of what order matters to; what's
found by key it keeps.

The main thread goes through the groups in order, *the replay*. A group
whose bodies the threads can check is given to them as soon as every
group it calls has had its effects worked out, and every group of 2 to 4
before it is done (a measure's, a const's, an opaque type's: *special*
groups). The replay takes in what each body found, in order, then works
out the group's effects, as checking one at a time would, and sends them
to every thread. A special group it checks itself, in its place, and
sends what it learned: a const's value, or, for a measure's or an opaque
type's, the group, which each thread checks too, as the replay did. Those
are few, and quick.

At the end, what each thread found by key is taken in. No two bodies
write the same key, but for what a special group's bodies write, which
every thread wrote the same.

A thread that panics, checking a body or learning what's before it,
which is T's mistake, stops there, and the replay panics with what it
did as soon as it's said. Until retrospective 26 the replay only did so
when it came to the body in the order, and gave the thread, which was
gone, the next body ready: one before it in the order, given out once
what it called was checked, then waited for it for ever.

Some bodies make up nodes, for a refined alias's predicate where the
alias is used, say. Their ids came from one counter, so they hung on the
order the bodies were checked in. Each body now has ids of its own for
them, 4,096 of them past `3 << 30`, by its place among the functions; one
that needs more takes them from the counter.

## When it checks one at a time

If a body doesn't check, a proof fails, a body takes ids from the counter
or a group's effects can't be worked out, the bodies are all checked one
at a time from the base instead. A program with an error costs what it
did, and a check more; what's said of it is what was said. A failed proof
is an error too, but checking goes on after it, and with 5 of P1, the
bodies after it in the order are checked knowing of it. Since step 121,
only a body that takes ids from the counter does that: the replay stops
at the first body that doesn't check, and goes on past a failed proof
(`docs/121-errors-at-once.md`).

The bodies are checked at once only if they're worth it: about 8 KB of
bodies for each thread, a body only typed (a library's, for `t check`)
counting a sixteenth. So `t check` of a small program checks them one at a
time, as it did. Up to 16 threads, or as many as the machine has, or as
many as `T_LANG_THREADS` says: `T_LANG_THREADS=1` checks them one at a time
always.

## How much it can do

A group's bodies can be checked at once, but its effects can't be worked
out before they're all checked, and its callers wait for them. t-fmt has
one group, its parser and its printer, of 5.8 s of its 6.4: with 16
threads, its bodies take what the slowest of them takes and their share of
the rest. t-chess's `main` takes 155 ms of its 270, and calls everything,
so it's last: checking its bodies at once saves a few milliseconds.

The libraries' bodies, checked in full for `t run`, `t build` and `t test`,
are core's, alloc's and std's, each at once: 1.10 s became 0.50 s. Each
thread checks each measure's body again, of which core has many.

## Tests

`programs_check_the_same_every_way` checks every program of `tests/t`
once one body at a time, and once at once, by turns on three threads and
on one that takes them last first, as far as what they need allows: what a
thread checks must not depend on what it checked before. It compares the
warnings and the error, in order, and every entry of every map of `Info`
that checking `fn main() {}` doesn't have; and it fails if checking at once
fell back to one at a time for a program that checks. It checks each as
`t check` does too, at once, which must find the same errors and warnings,
as the test it replaces did.

`libraries_check_the_same_every_way` checks the libraries each of the
three ways, in full and as `t check` does, and compares all of what
checking `fn main() {}` against them finds, the whole `Info`, with its
maps sorted, and what the checker keeps of them that a program's checking
goes on from: their traits, impls, closures, types and signatures.

They found, as this step was written: a measure's facts of each call of
it (`Info::measures`) not taken in; the holes of format strings whose
effects are warned of once every function's are known, not taken in; the
types of measures' receivers kept with type variables in them, whose
numbering hung on the thread; a failed proof read by bodies after it; the
order that changed from run to run; and, by a test that was there
(`libraries_typed_then_finished_are_libraries_checked_in_full`), the
types of closures not taken in, which no program reads, as a closure's
type leaves its body only through an opaque type, whose body every thread
checks. Breaking what's sent to the
threads or taken from them fails them: not sending a group's effects, not
taking in the holes, not having each thread check a measure's body. Two
breaks didn't: not sending why each function has its inferred effects,
and not taking in why each closure is what it is. Only an error's notes
read either, and a program with an error is checked one at a time. So
the first isn't sent; the second is still taken in, for the packages
after it, whose errors may name a closure of it.

Two paths no program of the tests takes have a test each, by a function
whose name the tests give: a body that panics as it's checked, of which
the replay must say the panic, not wait
(`a_thread_that_panics_is_given_nothing_more`); and a body with no ids
of its own, which takes them from the counter, so that the bodies are
checked one at a time instead, which must find all that checking them so
finds (`a_body_out_of_ids_has_them_checked_one_at_a_time`). Not putting
the base back first fails the second.

## What it doesn't do

- **Within a body.** t-chess's `main` is borrow checked in 130 ms, alone.
- **The libraries' bodies once.** `t run` and `t build` still check them
  all, at once; a cache of their check, or checking only those a program
  reaches, would take that away: step 120 checks only those
  (`docs/120-reached-bodies.md`).
- **Errors at once.** A program with an error is checked one at a time.
  It could be checked at once up to the first body that doesn't check, as
  one at a time stops there; an editor checks programs with errors more
  often than not. Step 121 does (`docs/121-errors-at-once.md`).

## Decisions

- **D1 (Claude's): the same as one at a time, exactly.** Not the same
  errors in some order, or the same program found right: the same of
  everything, to the editor's notes, so that one way can be tested against
  the other, on every program the tests have, with nothing to explain away.
  It costs nothing measurable: the order the groups are checked in is
  what the replay keeps, and the threads check what's ready in it.
- **D2 (Claude's): copies of the checker, not a checker shared.** Each
  thread has its own, made from the base in a few milliseconds; a checker
  shared would need a lock on everything it keeps, and its cells (`Cell`,
  `RefCell`) would all change.
- **D3 (Claude's): back to one at a time on an error.** Checking at once
  up to the first error would say the same, but needs the replay to stop
  and say what it had; and a failed proof changes what's warned of after
  it (5 of P1). An error costs one more check, once.
- **D4 (Claude's): ids by body.** The alternative was renumbering what a
  thread made up as the replay takes it in, through every map it's in.
- **D5 (Claude's): the order, fixed.** What a function calls is searched
  in the order it's written, where it was a hash set's: the order is
  what's compared, and it was found because it wasn't the same twice. Not
  the first written of the groups that can go next, which was tried: it
  checks `main` before what it calls, so a warning of `main`'s came
  before an error in what it calls, which stops checking, and eight tests
  changed what they said.

## Exercises

1. Why can't a thread start checking a body as soon as the groups it
   calls are checked, without waiting for a measure's group before it in
   the order that it doesn't call?
2. Two bodies of one group both fail a proof. Which is said first, one at
   a time? At once?
3. A body's checking reads whether a proof has failed (5 of P1). Write two
   functions where that changes what's warned of the second.
4. Why do the threads check a measure's body again, rather than be sent
   what the replay found? What would be sent?

## Reading

- Brent, *The parallel evaluation of general arithmetic expressions*
  (JACM, 1974): on `p` processors, work `W` whose longest chain is `D`
  takes at most `W / p + D`, and never less than `D`. t-fmt's group is its
  `D` here.
- Rust's parallel front end (`-Z threads`, on nightly since 2023), whose
  threads share one context, behind locks.
- The Glasgow Haskell Compiler's `--make -j`, which checks modules at
  once, and each module's bindings in order.
