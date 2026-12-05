# Step 122: checking a long body

Code: `logic::Contradictions` (`src/check/refine/logic.rs`), what the
logic said of each group of facts it was asked if they can all hold;
`facts::Facts` (`src/check/refine/facts.rs`), the facts of a path, shared
with the paths it parted from; `Walk::variants_of` (`src/check/refine.rs`);
`moves::Places` and `moves::MayMoved` (`src/borrowck/moves.rs`);
`regions::liveness` and `Liveness` (`src/borrowck/regions.rs`); and
`loans::Where` (`src/borrowck/loans.rs`).

Since step 119 a program's check waits for its slowest body, and a body's
check grew faster than its length. A body of `n` lets, each of the one
before, took 0.04 s at 100, 0.15 at 200, 0.76 at 400 and 4.65 at 800; a
`main` of 4,129 lines of `show(&mut out, "..")?;` took 38 GB and over five
minutes before it was stopped, and an array literal 1 s at 4,000 elements
and 16 s at 11,000 (step 101). Now (`t check`, best of 3, a Ryzen 9 7950X
of 16 cores; the most memory it took beside):

| | 0.129.1 | 0.130.0 |
|---|---|---|
| 400 lets, each of the one before | 1.08 s | 0.40 s |
| 800 such lets | 6.37 s | 1.23 s |
| 1,600 such lets | | 4.48 s |
| 400 lines of `show(&mut out, "..")?;` | 1.95 s, 590 MB | 0.28 s, 89 MB |
| 800 such lines | 8.41 s, 2.2 GB | 0.48 s, 154 MB |
| 1,600 such lines | | 0.84 s, 244 MB |
| 4,129 such lines | over 5 minutes, 38 GB (step 101) | 2.14 s, 756 MB |
| an array literal of 4,000 elements | 1.00 s, 148 MB | 0.20 s, 99 MB |
| of 8,000 | 3.63 s, 361 MB | 0.30 s, 137 MB |
| of 11,000 | 16 s (step 101) | 0.40 s, 181 MB |
| of 16,000 | | 0.63 s, 228 MB |

Of 0.129.1, the longer ones weren't run.

`t check` of t-fmt, of t-chess, of `fn main() {}`, and `t build
--emit-c` of `fn main() {}`, best of 7, each beside the other in turn:

| | 0.129.1 | 0.130.0 |
|---|---|---|
| `t check` of t-fmt | 1.44 s, 414 MB | 0.81 s, 397 MB |
| its slowest body | 0.7 s (`parser::items::impl_decl`) | 0.29 s (`parser::exprs::block_inner`) |
| `t check` of t-chess | 0.41 s, 106 MB | 0.25 s, 95 MB |
| `t check` of `fn main() {}` | 146 ms | 143 ms |
| `t build --emit-c` of `fn main() {}` | 151 ms | 152 ms |

What's said of every program of the tests and the examples, and of every
program of T's, is 0.129.1's, to the byte, as is the C a build of each
makes ("Tests").

## Where it went

Retrospective 26 asked that it be profiled first. With a profiler built
in, sampling one body checked over and over (`pprof`, in a build of its
own, not kept), the time went to four places, each growing with the body:

- **A failed proof's facts, asked again.** When a goal doesn't follow from
  the facts that share its variables, the logic asks whether the others
  can all hold, group by group (lemma P3 of
  docs/81-contradictions-and-fn-types.md): if they can't, no run gets
  there. A probe that's meant to fail fails that way each time: whether a
  call's effect can be cut (`cut_effects`), whether a loop keeps what's
  known at its start (`keeps_at`). t-fmt's `impl_decl` failed 9 proofs,
  which asked 1,167 times of a group, 798 of them of a group asked of
  before, one of about 30 facts taking 38 to 124 ms each time. It was
  over half of each of t-fmt's slowest bodies.
- **The logic's scans.** Which facts share variables with a goal was
  found layer by layer, each layer a scan of every fact; an equation was
  put into every other fact by scanning them all; and each fact of a
  conjunction was taken off the front of a list. Each proof of a body of
  `n` lets took `n` scans of `n` facts.
- **The move analyses.** What may have been moved, and where, was kept of
  every local at every point, most of them not born yet or gone: of a
  body of `n` statements, `n` copies of a map of `n` places, each with the
  place and span it moved at.
- **Copies of what's known.** Each edge out of a block took a copy of all
  that was known; and the copy of a `?`'s `Err` edge waits until the walk
  gets to its block, after all the `?`s after it. 4,129 `?`s held 4,129
  copies of a list that grew by about 3.5 facts a line.

And once those went, the borrow checker: its liveness, a `Vec<bool>` of
every local at every point; its regions, solved by going over every
constraint until none changed; every loan looked at, at every statement;
and the drops' state of every move path, a `Vec<bool>` copied at each
assignment.

## What's asked once

`Contradictions` keeps what `contradictory` said of each group of facts,
by what the group says, for the rest of the walk. That's sound, and the
same as asking again: what `contradictory` says of a group depends only
on its facts, on what kind of variable each of their variables is, which
never changes once it's made, and on which products the kinds already
have, as a lemma about the product of two variables names it by the one
`kinds` has if it has one, and a variable's number may order the
elimination. So the answers are dropped whenever a product is added. A
variable made later is greater than every one before, so no other order
changes. It's of the facts and not of the path: wherever a group comes
from, what it says is what makes it hold or not.

The logic's scans now look up which facts mention each variable, in an
index made once for each proof, and a fact's substitution updates only
those the index says mention the variable; the facts taken and their
order are as before.

## Facts a path shares

`Facts` is a list of the facts of a path: chunks other paths may share,
and its own after them. Before a block's state is copied for each edge but
the last (which takes it), its own facts go into a chunk (`share`), which
the copies share; one only the path itself still has takes them in
place. A copy holds what it learns after. The facts read the same as the
`Vec` did, in the same order: by index, from an index on, a prefix, cut
back to a length (`truncate`), and how many all of several begin with
alike, which compares the chunks they share by where they are. A chunk is
dropped one at a time, not by recursion, as a path may have one for each
line. Every proof reads them by reference, where one in a body with laws
copied every fact.

## Where each moved, only to say so

The move analyses (`moves`, `linear`, `gone_states`) worked out, at each
point, which parts of each local may have been moved and where. Only what
they decide depends on whether a part may have gone; where is only for
the error. Now each runs first without it, a part as a bit for a whole
local or in an ordered set for less (`Places`), and again with it only if
there's an error to say. A debug build always runs both, and checks they
decide the same. What must be gone is a meet over paths that doesn't
depend on what may be, so it's the same either way.

## The borrow checker

Liveness is worked out for each block's start, and at each point within
it as the walk over the block goes. Regions are solved by taking each
constraint's change on to the regions it reaches, until none changes,
which reaches the same least solution as going over all of them until
none did. The loans in scope and the drops' state of every move path are
bit sets; an assignment's moves come first in the drops' state itself, not
a copy, as `effect` does them again, to no change; a statement looks only
at the loans made there or of the local it gives a value, and at the pins
that start there; and whether a type is `Copy` is asked once of each type
a body's drops ask of. A debug build works out liveness and regions both
ways and checks they're the same.

## Tests

`failed_proofs_ask_of_the_same_facts_once` (`tests/proof_work.rs`): a
body of `k` calls of a function that may panic, each of a value nothing's
known of, so that each call's proof fails and asks of the same facts. It
takes 24 refutations at 10 calls and 54 at 40, about one more a call;
asked again, 123 and 483, which the test's bound fails. The counts of the
other tests of `proof_work.rs` went down where the cache answered, and
with it turned off they're 0.129.1's, to the one.

`places_have_what_a_set_of_places_has`: `Places` against a plain set of
places, at random, through what the move analyses do with it. And of
`Facts`, `facts_read_as_the_list_they_are`, against a plain list, at
random, through pushes, shares, copies, cuts and prefixes; and
`a_long_path_is_dropped`, of 200,000 chunks.

A debug build runs both of each analysis changed and checks they agree:
the move analyses with and without where each part moved, liveness at
each point from the blocks' starts and as a set of every local at every
point, and regions by worklist and round by round. Every test runs in a
debug build, so every program of the tests is checked both ways.

And by hand, not kept: `t check` of 3,131 programs, every one of the tests,
the examples and T's programs, said the same as 0.129.1, to the byte, and
`t build --emit-c` of 3,109 made the same C or said the same; and each of
T's programs passes its own tests.

Breaking each part fails them:

| Broken | What fails |
|---|---|
| a group asked of before not looked up | `failed_proofs_ask_of_the_same_facts_once`: 123 and 483 refutations |
| a part of a place, of `Places`, not covered by a prefix of it; a meet of one side only; a join that keeps the parts a whole has | `places_have_what_a_set_of_places_has` |
| what's moved without where: a part of what's used not looked for | three programs, by the debug check |
| liveness at a `dead` that drops | the debug check, in over half of the 93 programs named for drops or `discard` |
| regions: a change not taken on | every program, by the debug check |
| loans made at a point not put in scope | the golden tests, which overflow the stack |
| pins not looked at where they start | one program |
| an enum's variants kept by its name, not its type | the golden tests, which overflow the stack |
| how many facts paths have alike: only as far as the chunks they share | `facts_read_as_the_list_they_are` |
| a copy's facts not shared | nothing but what it takes |
| what `contradictory` said kept when a product is added | nothing |
| an assignment's moves not first, in the drops' state | nothing, and the C of all 3,109 programs is the same: the builder moves a value into a temporary before the assignment, so none moves out of the place it gives a value |

## What it doesn't do

- **Proofs that read every fact.** Each proof reads all the facts that
  share variables with its goal, which in a body of lets each of the one
  before is all of them: a body of 800 such lets still takes 1.2 s, and
  of 1,600, 4.5.
- **Joins by reference.** Sequential `if let`s that each set one `Option`
  still double what's known at each (`backlog/joins-by-reference.md`).
- **The states of every block.** Each block's start keeps a set of every
  move path, loan and local, as bits now, and a body of more lines has
  more blocks and more of each: what they take still grows as the square
  of its length, in an eighth of the bytes.

## Decisions

- **D1 (Claude's): what `contradictory` said is kept for a walk, and
  dropped when a product is added.** Keeping it across bodies would need
  the kinds of each body's variables in the key, and the answers kept for
  the threads too; and keeping it across new products would need to show
  that a product added can't change an answer, which the elimination's
  order can.
- **D2 (Claude's): the move analyses run twice when there's an error.**
  One analysis that kept where each part moved only for the parts it had
  to, would need to know which before it knew; an error is rare, and the
  second run is of one body.
- **D3 (Claude's): a list of chunks of our own, not a persistent vector
  from a crate.** About 200 lines, with a test against a plain list,
  where a crate's vector is a dependency for a structure the walk uses
  only by pushing, cutting back and reading in order.
- **D4 (Claude's): the walk's order kept.** Walking an `Err` edge's block
  first would hold one copy at a time, but numbers the logic's variables
  in another order, which can change what a proof finds and the order
  things are said in.

## Exercises

1. Why must `Contradictions` be cleared when a product is added, and not
   when any other variable is?
2. A path shares a chunk with ten others and cuts back into it. What does
   it copy, and what do the others see?
3. Why does the move analysis without spans decide the same as the one
   with them? Where would it not, if `must` depended on `may`?
4. The regions' worklist takes a constraint's change on only when the
   region it's from grows. Why does that reach the least solution?

## Reading

- Driscoll, Sarnak, Sleator and Tarjan, *Making data structures
  persistent* (JCSS, 1989): versions of a structure that share what they
  have in common. `Facts` shares a prefix, the simplest case: a path's
  versions only ever grow at their ends.
- Kildall, *A unified approach to global program optimization* (POPL,
  1973): the worklist, and the maximal fixed point it reaches whatever the
  order, which is why the regions and liveness can be worked out in
  another.
- Khedker, Sanyal and Karkare, *Data Flow Analysis: Theory and Practice*
  (2009), on bit vector frameworks: liveness and what's initialized as
  bits, a block at a time.
