[← Backlog](../BACKLOG.md)

# Claims T can't prove, proved in Lean

For what's still out of T's reach once a claim can call T's functions and say what's in an array
([claims-in-t.md](claims-in-t.md)): heavy mathematics, a compressor. The owner decided on 22 Dec
2026 that such a claim is proved in Lean, by whoever wants it (`CLAUDE.md`, Decisions). Why Lean:
it's from 2013 and released monthly, has 25 other checkers of its proofs and Mathlib, and agents
know it. Anthropic's AnTT, which Rattle's proofs are in, is made to be embedded, but was three
months old, not maintained, and audited by nobody outside (its `docs/overview.md`, Dec 2026). A
prover of T's own would need the tactics and libraries that are most of Lean's 219,000 lines.
Aeneas does the same for safe Rust, to Lean, F*, Coq and HOL4: what's hard is a program made into
mathematics, not which prover.

## Lean isn't a crutch

The danger isn't unsoundness, as with `unsafe`: nothing is assumed. It's that each refusal of the
checker's gets answered by a Lean proof, and the checker stops learning. So it can't:

- **Nothing of T's asks for it or takes from it.** Lean proves what a program does beyond what T
  checks. It never stands in for a proof T asks for: an index, an operator, a refinement. Those
  are T's checker's, or `get`, or `with panic`. So `t` needs no Lean to check or run anything,
  every refusal still presses on the checker, and a mistake in what writes the Lean can make a
  claim wrong but never a program unsafe.
- **What Lean does with ease is T's to learn.** Each retrospective asks it, as `CLAUDE.md` says:
  a claim T's refinements could say, or a step that's only arithmetic about indexes, is a finding
  about the checker, as a program's `FRICTION.md` is.

## What says the Lean is the program

A proof is of the Lean function. What ties that to what runs, weakest first:

1. **Tested.** The same inputs through T's interpreter and Lean's `#eval`, on the tests' programs
   and random ones, as `compiled.rs` compares the interpreter and the C backend.
2. **Checked for each function.** What MIR means, written once in Lean: a function `run` of a body
   and its inputs. `t` writes the function's MIR as data, the readable Lean function, and a proof
   that `run` of the one gives what the other does, which Lean checks. What made the readable one
   is then trusted for nothing.
3. **Proved once, for every program.** The translation itself written in Lean, with a theorem that
   what it gives does what `run` does. The most work, and done again as it changes.

Start with 1, and design for 2. With 2 done, trusted still: `run`, which is a definition, so it's
read and tested and never proved; `t` up to MIR, and its printing of it; MIR to C, the C compiler,
the machine; Lean's kernel. T has one MIR, which the checker checks, the interpreter runs and the
C is made from (`docs/32-mir.md`), so it's the one place to translate from.

Where T and Lean differ, each needing an answer in the design note: a panic, an operator's
overflow, a call that never returns, running out of memory or stack, `&mut` kept in a struct,
effects and what `Os` reaches, floats. `unsafe` and threads are left out at first.

## Tried by hand, on 0.145.0 and Lean 4.37.1

[sort.t](lean-claims/sort.t) is an insertion sort, `with {}`: T proves every index and that nothing
overflows. [Sort.lean](lean-claims/Sort.lean) is the same by hand, with the claim that what it gives
is in order and has the values it was given.

- 12 lines of T, about 4 of claims, 46 of proof, which `lean Sort.lean` checks in 0.7 s, with no
  Mathlib. Each `while` is a recursive function, and `&mut [i64]` an array taken and given back.
- The proof has one idea, `SortedBut`: all in order but the value still sinking. The rest is
  indexes, by `omega` and `grind`.
- Five broken sorts are refused: backwards, one swap only, the last value skipped, a value lost,
  and nothing given back. `Sorted` alone is proved of a sort that gives back an empty array: a
  claim can be true and not what was meant.
- The T and the Lean sort 304 arrays alike, random ones with `i64`'s least and greatest among
  them. The Lean's integers have no bound, which a sort, only comparing, can't tell.

To run it: `elan` (`elan-init -y --default-toolchain leanprover/lean4:v4.37.1`), then
`lean Sort.lean`.
