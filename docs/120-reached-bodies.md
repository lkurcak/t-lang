# Step 120: checking what a build reaches

Code: `check::check_lowered` (`src/check.rs`), which checks a program as
`t check` does, then lowers it; `mono::lowered` (`src/mono.rs`), which
makes the copies `monomorphise` makes, stopping before one that needs a
library's body that was only typed, or a const's value not worked out
(`Mono::drain`, `Mono::consts_read`); `Checker::finish_library_fns`, which
checks those bodies in full; `Checker::work_out`, which works out those
consts; and `Checker::only_typed`, which now leaves a library's const whose
value the logic knows to be checked with the types.

`t run`, `t build` and `t test` checked the bodies of core, alloc and std
in full every time, borrow checking them and proving what they say: 0.50 s
of every build at 0.127.0, at once on 16 threads, and 1.10 s at 0.126.0
(`docs/119-parallel-bodies.md`). A program reaches a tenth of the libraries'
functions: t-chess about 80, t-fmt about 140, of about 920 whose bodies
`t check` only types (Q4, 0.94.2). Now a build checks in full the ones
lowering reaches, as it reaches them, and no others (best of 7, of 5 for
tcalc, t-life, t-nonograms and t-maze, a Ryzen 9 7950X of 16 cores):

| | 0.127.0 | 0.128.0 |
|---|---|---|
| `t build --emit-c` of `fn main() {}` | 0.49 s | 0.15 s |
| `t build --emit-c` of tcalc | 0.59 s | 0.34 s |
| `t build --emit-c` of t-chess | 0.74 s | 0.47 s |
| `t build --emit-c` of t-life | 0.80 s | 0.59 s |
| `t build --emit-c` of t-nonograms | 1.03 s | 0.84 s |
| `t build --emit-c` of t-fmt | 2.00 s | 1.88 s |
| `t build --emit-c` of t-maze | 3.51 s | 3.52 s |
| `t check` of `fn main() {}` | 0.14 s | 0.14 s |
| `t check` of t-chess | 0.40 s | 0.39 s |
| `t check` of t-fmt | 1.41 s | 1.42 s |

The C each of them makes is 0.127.0's, byte for byte, of a debug build and
of a release build. A build takes less memory: of `fn main() {}` 66 MB at
most, from 193, of t-chess 111, from 214, and of t-fmt 429, from 487. The
more a program reaches, the less it saves: t-maze reaches 244 library
bodies, which checked one at a time take what checking all of them at once
on 16 threads did ("What it doesn't do").

## What a build reads of a library's body

Lowering a program, lifting and then monomorphising it, reads of a
function's body what checking it in full found: its MIR, which operators
were proved not to panic, its closures, the projections and calls the
types of its MIR were written with, and, of a const, its value. Lowering
comes to a function by a call or a value of it in a copy's MIR, by an
impl's method for a trait's, or by drop glue, and makes a copy of it at
type arguments from its MIR.

`monomorphise` takes the copies it has to make off a stack, and making one
pushes those it needs. `lowered` does the same, but before it makes one,
it looks at what that needs: if the function's body was only typed, or its
MIR, or its closures', reads a const whose value isn't known yet, as a
value, a length in a type, or in its signature's predicates, which a debug
build checks, it puts the copy back where it was and stops. The checker
checks those bodies in full (`finish_library_fns`) and works out those
consts (`work_out`), and the copies go on from the one it stopped at,
reading what the checker knows now (`Mono::rebind`).

Lemma R1: what `lowered` makes of a program is what `monomorphise` makes
of it checked with every library body in full.

1. What checking a library body in full adds to what's known, apart from
   notes for an editor, is the same whichever others were checked in full
   before it: of the others it reads only what `only_typed` leaves to be
   checked with the types, which is what P1 of step 119 lists, so it's
   what checking them all adds, of its own keys (its nodes, its closures,
   its symbol).
2. A copy reads, of what checking found, what's of its function and of the
   closures in it, and the values of consts. When it's made, each is
   there, as it would be with every body checked.
3. So each copy is what it would be, and pushes the copies it would. The
   stack is the same at each step, so the copies are made in the same
   order, and given the same names and ids.

But a const read where `consts_read` doesn't look, in a predicate in a
body, or where a projection stands for a type with a length, is only found
as the copy is made. Then the copy is made with 0 for it, and noted
(`Mono::missing`); the copies stop there, the const is worked out, and
they're all made again from the start. Each start knows a const more, so
it ends. Of the programs of the tests and the examples, one starts over,
once (`core::time::MAX_SECS`); of t-chess, t-fmt, t-life, t-maze,
t-nonograms and tcalc, none.

The kernels of a package whose PTX a program wants are lowered on their
own as it's built (`gpu::ptx`), from the kernels. A dependency's functions
are copied only where they're used, as the libraries' are, so what its
kernels reach the rest of the program may not. `check_lowered` lowers
them too, the same way, after the rest, so what they reach is checked in
full before they're built. t-mnist's trainer on the GPU found it, as the
step was being finished: its kernels, t-libs' `nn_gpu`'s, call `f32::exp`,
and nothing else of it does.

## What P1 left out

Step 119's P1 lists a const's value, as the logic knows it, among what a
body's checking reads of the others'. `only_typed` kept to be checked with
the types the libraries' exported consts and statics, as no program can
name another. But a library's own bodies name its consts, and its exported
signatures may too. Finishing every library body at once checked them in
their order, each const before what names it, so it never showed; checking
only `alloc::map`'s `halve` in full, before its consts `CAP` and `MIN` were,
failed its proof, "`unwrap` may panic, but `halve` doesn't say `with
panic`". Seven programs of the tests found it, in five functions. And `t check` of a
program calling an exported function whose predicate names such a const
couldn't know its value, so a proof that `t build` made might fail.

Now a library's const whose value the logic knows, of an integer type,
`char` or `bool` (`refine::Known`), is checked with the types, exported or
not: eight more, all `usize`. `libraries_check_the_same_every_way` couldn't
find it, as it finishes them all; the new test did.

## Consts

`check` worked out every const's value, the libraries' too, in every
program, and kept the libraries' for the next program in the process
(`LIBRARY_CONSTS`). Lowering works out a program's own once it checks, as
before, as they may fail, which is the program's error; a library's that
a type has as its length, at the same time, as every copy of the type
needs it; and the rest of the libraries' as the copies come to them. It
doesn't read `LIBRARY_CONSTS`, so what's known of a program (its `Info`)
is the same whatever the process lowered before it. And the program is
lifted once: it was lifted again for each const that needed a body checked
in full, 58 times for t-fmt as this step was first written.

## Where it's used

- `t run`, `t build`, `t test`, `t mono`, and the tests: `check_files`
  lowers the program as it checks it, and `CheckedProgram::lower` hands
  that out, once.
- `t check`: as it was, the libraries' bodies only typed.
- An editor: a program as `t check` checks it, where it was checked as `t
  build` did, every library body in full, the first time; the libraries
  themselves, for their notes and going to a definition in them, in full,
  as before.
- A rename, an editor's or a naming warning's fix's: the renamed program
  as `t check` checks it. It was every library body in full until 21 Dec
  2026, which a process works out once: `t check` of a program with a
  badly cased name took 1.34 s where it took 0.23.

## Tests

`lowering_what_it_reaches_makes_what_lowering_it_all_makes` lowers every
program of `tests/t` and every example both ways, as `check_files` does and
checked with every library body in full, and compares the copies (what
`t mono` prints), the C of a debug build and of a release build, which
leaves out the checks that were proved, and the C of their kernels: or the
error, if it doesn't check. And of a program whose kernels, a
dependency's, call `f32::exp`, which nothing else of it does: no program
of the tests made PTX of a kernel that reaches what the rest doesn't.
Without lowering the kernels as it's checked, it fails.

Breaking it fails it: lowering with what was proved as lifting found it,
before the bodies the copies stopped for were checked (a debug build's C
differs); putting the copy it stopped at at the bottom of the stack (the
copies' order differs); not starting over for a const found missing (a
copy with a length of 0, which the C generator refuses). Two breaks don't:
not looking for consts before a copy is made, which starting over makes up
for, at the cost of starting over (t-life, t-maze and t-nonograms each did,
once, for `Duration::from_millis`'s predicate, until a signature's
predicates were looked at); and not taking a body's closures again once
it's checked in full. What checking in full settles of a closure is the
lifetimes of its result (`settle_result`), which lowering erases; they're
taken again anyway, as a closure is what the checker says it is.

The internal errors of P1 were found by `programs_check_the_same_every_way`,
which checks every program of the tests, now lowered as it's checked.

## What it doesn't do

- **Finishing at once.** The bodies lowering reaches are checked one at a
  time, about one each time the copies stop: t-maze's 244 in 241 stops,
  0.43 s. Checking them at once needs the copies to look past the one they
  stopped at, at those queued and what they need, which is in another
  order.
- **The libraries' types.** `t check` and a build both type every library
  body, every time: 0.15 s of `t check` of `fn main() {}`. A cache of
  their check on disk would take that.
- **What's reached, once.** A build checks in full the library bodies it
  reaches every time it's run.

## Decisions

- **D1 (Claude's): check what's reached, not keep the libraries' check.**
  The other way was a cache on disk, once for each `t` binary: a format for
  the 130 or so fields the checker keeps, and a cache to keep right. This
  costs nothing on disk, the first build costs what the next does, and
  it's what `t check` began (Q4).
- **D2 (Claude's): the same as checking them all, exactly.** The same
  copies, in the same order, with the same names: so a test can compare one
  way with the other on every program, and a release build leaves out the
  same checks.
- **D3 (Claude's): stop before a copy, not after.** A copy made without its
  body's MIR would push other copies after it, so going back would mean
  undoing them.
- **D4 (Claude's): start over for a const missed.** Rather than look
  everywhere one may be read: the places looked at are where nearly all
  are, and starting over is right whatever's missed.
- **D5 (Claude's): a library's consts the logic knows, checked with the
  types.** Eight small bodies, rather than finishing a body's consts before
  it, which would have to know which consts each body's proofs read.
- **D6 (Claude's): lowering keeps no library consts across programs.** What
  checking a program finds is the same whatever was checked before it in
  the process, as the tests check many in one.

## Exercises

1. Why does `lowered` put the copy it stops at back where it was on the
   stack? What would differ if it put it at the bottom?
2. A library's exported function says `n: { n: usize | n < CAP }`, and
   `CAP` isn't exported. Before this step, what could `t check` of a
   program calling it say that `t build` wouldn't?
3. Why can't checking one library body in full change what's known of a
   body that was checked in full before it?
4. Why does starting over end? At most how many times can it start over?

## Reading

- Rust's query system (`rustc_middle::query`, the "rustc dev guide",
  chapter "Queries: demand-driven compilation"): a function's MIR is built
  and borrow checked when something asks for it, and the answers are kept,
  on disk too, for the next build.
- Salsa, the library rust-analyzer's queries are built on, which works out
  what changed since the last time and only that.
