[← Backlog](../BACKLOG.md)

# A proof that fails, past enumerated ranges

Found by retrospective 28's random loops: a function of two nested loops
over ranges, the inner one enumerated, with a sum that can overflow, takes
seconds to minutes to check. The sum's proofs fail, as it can overflow: in
a function that says `with {}` that's an error, and in one whose effects
are inferred it's `panic`, so the program is accepted, after as long.

```text
fn f(n: usize, m: usize) -> u64 {
    let mut acc: u64 = 0;
    for r in 0..m {
        for (q, i) in (0..r).enumerate() {
            acc = acc + (q * n + i) as u64;
        }
    }
    acc
}
```

| `t check` of it | 0.131.0 | 0.136.0 | 0.136.1 |
| --- | --- | --- | --- |
| as written | 0.2 s | 23 s | 2.6 s |
| a second enumerated loop inside | 0.2 s | 94 s | 72 s |

Since 0.132.0, step 124, where a range of `usize`s became a bounded
iterator: what a loop over one knows has its `most()` in it, and its laws,
and the walk guesses counts by them (docs/123-counts-inferred.md). 0.131.0
knew less, and its proofs had few cases. Retrospective 27 timed only
programs that check, whose proofs mostly succeed, early.

## Where the time goes

A proof that fails looks at its cases until it finds one that can hold.
With two enumerated loops, each failed proof of the sum runs to the limit
of 512 cases, 10 to 15 seconds, and there are six: `*` and `+`, each in
the first walk and again in the walks with guesses. Profiled with a
scratch build as step 122's, `pprof` behind an environment variable, and
Fourier–Motzkin runs counted by where they're asked:

- 97% of the time is Fourier–Motzkin (`impossible`), on cases of about
  120 atoms, a third of it in hashing its constraints.
- Most runs are at the inner nodes of the tree of cases, where `refuted`
  checks the atoms so far before it splits the next disjunction: about 30
  a case. Of the facts' 30 or so disjunctions most are decided by the
  rest, one way, and each is split again below every branch above it, at
  the cost of a run or two.
- Each case's `lemmas` asks the sign of each factor, two runs more.
- The disjunctions: what each `next` says of `Some` and `None`, its laws
  (`most()` goes down by one, or both are 0), the same law four times over
  for four reads of `most()`, and `!(b == 1)` of a boolean, which `nnf`
  makes `b < 1 || b > 1`.

0.136.1 made a measure's `if` one disjunction of two cases where it was
two, of three that can hold (`Walk::choose`): 488 cases a proof to 66 for
one loop, but two loops still reach 512.

## Ways to try

Measure each, on the program above with two loops, and on the corpus, as
an answer may change where a limit is reached:

- **Decided disjunctions first,** as DPLL's unit propagation: commit to
  the alternative the atoms leave, once, above the branches. Tried at the
  root alone (each disjunction tested there, committed where all but one
  alternative is refuted, until none is): 78 s to 37 for two loops, 2.9 to
  1.6 for one. At every node, with what's refuted kept for the subtree,
  it would do more; a lemma made of a different order of atoms may differ,
  as at most 64 are made.
- **`!(b == 1)` of a `Kind::Bool` as `b == 0`,** not a disjunction.
- **Fewer disjunctions to start with:** past the loop's head the walk
  knows `next` gave `Some`; the laws of four reads of one `most()` are one.
- **A budget of runs a proof,** cutting to "can't prove" as the case limit
  does: bounds the time, but must sit above what every proof that succeeds
  takes, in the tests and every program of T's.

`failed_proofs_past_a_ranges_most` in `tests/proof_work.rs` bounds the
work of one enumerated loop alone; a test of the two above belongs with
the fix.
