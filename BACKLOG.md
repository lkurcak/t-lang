# Backlog

## Now

1. What fewer facts prove after a walk that knew more: the logic's 64 lemmas of products a
   proof, made in an order that what a guess that falls adds can't push the needed one out of
   (`halves` in `docs/130-one-way.md`). Since 0.139.1, 2 of `scripts/guess_loops.py`'s 1,500
   programs are refused that 0.139.0 took. Time the random loops and t-fmt's check with it.
1. Owner: `i128` and `u128`, for t-aoc26's eleventh day, which keeps locations past `i64` as
   two base-10 limbs? Deliberately missing (`docs/11-integers.md`), as the logic's constants
   are `i128`s: it would need wider ones, or every `i128` operator could panic.

## Later

- One-way guesses that hold and prove nothing: 17 of t-fmt's bodies carry them in walks that
  prove what 0.137.0's did, about 40 ms of its 2 s on one thread (0.139.1). Knowing a guess
  proves nothing takes the walk with it; measure what a cheaper sign would cost first.
- A counted variable's way at an outer loop, the first time round: the first walk's trial pins
  it at each inner loop, so where a failed proof takes both its bounds, that it only goes down
  holds there at each outer loop, and falls a loop a walk in the walks; four loops deep, past
  `GUESS_WALKS` ("What it doesn't do" in `docs/130-one-way.md`). A pin no stronger than a
  count's guesses needs what the iterator had as the loop started, which the first walk doesn't
  read.
- The first walk with guesses tries again each proof the first walk failed: where every proof
  fails for want of what no guess says, it fails them all again, 17 s of the random loops' 49 on
  one thread (0.139.0), proofs that hit the limit of cases or of constraints most. Trying each
  with the guesses before the walk cost as much as the walks it saved (D8 of
  `docs/130-one-way.md`).
- Queues and chains, what step 131 left out (`docs/131-queues-and-chains.md`), each once a
  program needs it: a bounded `chain`, while its two `most()`s fit a `usize`; what a chain gives,
  known as either of its iterators' items, a role of its own; a deque's `iter_mut`, which needs
  `RawBuf` to lend two parts at once; a heap that gives the greatest first, by a `Reverse` in
  core; `empty`, `repeat` and `from_fn`.
- Strides, what step 128 left out (`docs/128-step-by.md`), each once a program needs it: an
  exact `len`, `(a..=b).step_by(s)`, `rev()` of one, and `step_by` of every iterator, which
  needs `nth`, its laws, and what its values are.
- What `collect` puts in a collection known to be refined: `let l: List<{ x: u8 | x < 3 }> =
  it.collect()` isn't proved where each of `it`'s values is below 3, as `C` is made by its
  bound's `empty`, which the walk can't follow; a sink's values are what was pushed ("What it
  doesn't do" in `docs/127-collect.md`).
- Collecting `Result`s, stopping at the first error, as Rust's `Result<Vec<T>, E>:
  FromIterator`: a `FromIterator` method saying it's done, which `collect` asks after each
  `push` (`docs/127-collect.md`).
- `no_polymorphic_recursion`'s `(any impl)` reaches inherent impls' generic methods too
  (`Checker::unknown_uses`), which no unknown impl's dictionary calls: a cycle through one is
  refused that isn't there. Found in step 127, which a generic `from_iter` hit; write the
  program that shows it first.
- [Groups to have their effects inferred by what names mean](backlog/groups.md), not how
  they're spelled: a variable named as a function nested in another function still puts the
  two in one group, where an error loses the note of where an effect comes from and an impl
  found by a function's effects fails. Built, and t-fmt's check takes twice as long with it,
  as true groups wait for what they call: bodies checked ahead of what they call come first.
- A proof that fails past ranges still costs more than with 0.131.0: two enumerated loops in
  a range's loop check in 0.43 s, 0.17 then; of 300 random loops, the slowest 2.3 s. Each failed
  proof splits about 30 disjunctions, a dozen decided by the facts, and runs Fourier–Motzkin at
  each split, on about 200 atoms. A decided disjunction committed once, above its splits, as
  unit propagation does (tried at the root alone on 0.136.1: half the time), or an alternative
  tried by its variables' ranges before Fourier–Motzkin. `!(b == 1)` of a `bool` as one atom
  ran Fourier–Motzkin a tenth less, and was no faster (0.136.2).
- Stopping the bodies the threads are checking once the replay has an error: each finishes the
  one it's on, up to t-fmt's slowest, 0.3 s ("What it doesn't do" in
  `docs/121-errors-at-once.md`). Measure the wait first.
- The library bodies a build reaches, checked at once: one at a time today, about one each
  time lowering stops, t-maze's 244 in 241 stops, 0.43 s of its build. Lowering would look
  past the copy it stopped at, at those queued ("What it doesn't do" in
  `docs/120-reached-bodies.md`).
- The libraries' check kept on disk, once for each `t` binary: every `t check` and build types
  all their bodies, 0.15 s of `t check` of `fn main() {}`. A format for the checker's 130 or
  so fields, and a cache to keep right (D1 of `docs/120-reached-bodies.md`). Each library
  module costs every check, used or not: step 131's deque and heap, 4.6% more lines, took the
  empty check from 147 to 164 ms, spread over typing bodies (6 of 48 ms of CPU), the checker's
  copies, `no_polymorphic_recursion` and impls; and each measure takes about 0.2 ms checked in
  full, however short (the heap's `len`, `self.items.len()`).
- Less memory checking at once: each thread copies the checker, so t-fmt's check takes 411 MB
  at most, from 159 (step 119). Most of what's copied no body writes, and could be shared.
- What's left of checking an empty program (27 ms in the test profile, from 52): the
  checker's copy of the libraries' types of every expression (`Typed`) and type variables,
  `no_polymorphic_recursion` working out the libraries' calls again for each program, and
  the parsed libraries copied when a program is read.
- [Checking time still doubles](backlog/joins-by-reference.md) with each `if let` in a row
  that sets the same variable (fourteen take 15 seconds): where branches meet, name a
  branch's value rather than copy what's known of it (#150; "What it doesn't do" in
  `docs/61-proof-search.md`). Due once a function takes over about 2 seconds to check;
  t-fmt's slowest takes 0.3 s. A generated test's loop with forty `if`s in a row,
  each setting the same variable, took 74 seconds.
- Proofs in a body of lets each of the one before read every fact: 800 such lets take 1.2 s
  to check, 1,600 take 4.5 ("What it doesn't do" in `docs/122-long-bodies.md`). Which facts
  mention each variable, kept by the walk as facts come and go, rather than made for each proof.
- `usize::MAX`: today it's `core::num::greatest::<usize>()`, which is hard to find. Make it
  findable, or add associated consts.
- What a `&mut` a call gives points to: `{ r: &mut M | r.rows() == 3 }` can't be proved
  where its function gives back its `&mut` parameter (that lends `*m`, which forgets it), nor
  is it known where it's called. Once a program needs one ("What it doesn't do" in
  `docs/116-reference-results.md`).
- A lint for an assignment into a box a call gives, `make().a = 2` or `*Box::new(1) = 2`:
  what's assigned goes with the box at the end of the statement, as Rust allows too ("What it
  doesn't do" in `docs/115-places-through-calls.md`).
- `t fmt` never breaks a long chain of method calls, nor a long refinement: `Enumerate`'s
  `next` in `core/iter.t` is a line of 120 characters, and t-libs' `nn` has some of 250. A
  refinement that doesn't fit could be `{`, then `r: T |`, the predicate broken at `&&` and
  `||` as an `ensures` is, and `}`. Any change to `t fmt` is ported to t-fmt in the same
  change.
- `enumerate`'s index in code generic in its iterator: `fn f<I: ExactSizeIterator>(it: I)`
  doesn't know it's less than `it.len()`, as the checker reads an iterator's own signatures
  only at a type it knows. Once a program needs it (`docs/117-what-enumerate-counts.md`).
- Kernels, what step 114 left out ("Deliberately missing" in `docs/114-kernels.md`): a launch
  typed by its kernel, which proves its refinements and refuses a wrong argument when it's
  checked (since 0.122.1 `cuda` refuses one when it runs, by what `ptx()` says each parameter
  is); shared memory, barriers and atomics, for a sum or a tiled product; 2-D grids; kernels
  generic in their element type (t-libs' `nn_gpu` is `f32` only). Each once a kernel needs it.
  `nn` on the GPU didn't need shared memory: its slow kernel was one sum in order over a
  batch, and summing each image's apart fixed it. Its kernels, a thread an element, keep the
  GPU busy but use little of it on small layers, which tiles would; LeNet-5 takes 0.68 s an
  epoch (t-libs' `FRICTION.md`, "`nn` on the GPU").
- A C library loaded when it's first called, as `dlopen` does, so one program can use a GPU
  where there is one: `links` links it into every program that depends on the package, so
  t-mnist's trainer on the GPU is a second program (its `FRICTION.md`).
- FFI for graphics and windowing: `#[repr(C)]` structs, `Plain` where every field is and
  nothing pads them (vertices), and C function pointers, called and given (GL's functions are
  looked up at run time; GLFW's callbacks are exports by address). Once a graphical program
  starts ("Deliberately missing" in `docs/112-ffi.md` and `docs/113-plain.md`).
- FFI, the rest steps 112 and 113 left out, once a library needs one: C writing T's memory
  after a call (`Ptr::to_mut`, for CUDA's asynchronous copies), offsets of an address, `bool`
  lent for C to read, `byte_len()` known to be `len()` times `size_of::<T>()`, C's variadic
  functions.
- A struct's lifetime parameter that no field uses borrows nothing: `struct Arg<'a> { at:
  Ptr<u8> }` is accepted, and `Arg::of(&x)` outlives `x`. Refuse it, as Rust does, or count it
  as a borrow, as Rust's `PhantomData<&'a ()>` does; t-libs' `cuda` holds `&'a [u8]` of
  `core::slice::empty()` instead, as `&()` is a temporary (its `FRICTION.md`).
- Builds for the machine they run on: `-march=native` took t-mnist's LeNet from 6.9 s an epoch
  to 5.6 and its MLP from 0.70 to 0.47, the same bits, as nothing fuses or reorders (step 105's
  benchmarks, in `f64`, didn't move). A `t build` option for it, or target features by name.
- [What else MNIST found](backlog/mnist-findings.md): `panic` of a formatted message, `for`
  with an `invariant`, and `String`s beside `&str`s.
- [What the maze agent found](backlog/agent-findings.md): the solver's 400 constraints per
  case with a struct's invariants in scope, `sort`, `saturating_mul`, an array literal's
  refined elements, and `0..50`'s type.
- An index into a slice in three nested `for` loops, `a[i * n + k]`, isn't proved, though in
  two it is ("the proof exceeded the solver's checked integer arithmetic range"); a function
  whose parameters say the bounds is (`at` in `docs/105-float-speed.md`).
- Sums of what isn't a slice, in `sum`'s order: of an iterator of floats (a stack of partial
  sums, as a binary counter keeps), and of a function's values, `Σ (x_i - m)^2`, without a
  slice of the terms ("What it doesn't do" in `docs/108-sums.md`).
- The interpreter checks every slot of a list's buffer each time it's indexed (`RawBuf::slice`
  looks for one uninitialised), so filling a `List` by `l[i] = v` is quadratic: 4,000 values
  0.3 s, 16,000 4.3 s, where `push` takes 0.8 s for 16,000. Found writing step 108's family.
- A release build that tells the C compiler what the borrow checker proved of aliasing: a
  function's `&mut` slice shares no values with its other arguments, as Rust's `noalias` says,
  so a loop over both needn't be versioned for it. Compilers mostly honor `restrict` only on
  pointer parameters, so a slice's pointer would be passed apart from its length. Measure first
  with `bench/float/run.py`; telling it an index is in range bought nothing (docs/105).
- A call of an open opaque result, `-> impl Fn() -> u8` with no `with`, from a function that
  says its effects: the message says where the result's bound can say them, but offers no edit
  (it would add `with ..` to the bound, in the other function); see "What it doesn't do" in
  `docs/104-open-fn-bounds.md`.
- The math vectors (`scripts/math/vectors.c`) for the double-double paths' tables, `LN1`, `LN2`
  and `SINCOS` as `sincos_core` reads it: since step 106 only an input the quick path can't
  decide reaches them, so an input per interval needs a search for hard ones in each; and a
  second search for any branch of a slow path that none of the hardest reach.
- IEEE 754's other functions in turns, `tan_pi`, `asin_pi`, `acos_pi`, `atan_pi` and
  `atan2_pi`, once a program wants one (D3 of `docs/103-more-math.md`).
- Floats, what step 101 left out (`docs/101-floats.md`): refinements of floats (measures like
  `is_finite` first, so `{ x: f64 | x.is_finite() }`), `%` (exact, as C's `fmod`),
  hex float literals, a wrapper that's `Eq` and `Ord` by `total_cmp`, atomics of floats, and
  faster text (Ryu to write, Eisel-Lemire to read past the fast path: today reading 17 digits
  takes the interpreter about 160 ms). A posit type, if machines get them, would be `Eq` and
  `Ord`, beside `Float` under a shared supertrait.
- The logic can't bound `2 * i * (2 * i + 1)` from `i < 1000`, a product of two linear terms
  in one variable, though it bounds `i * i`; and the message's "known here" leaves out the
  range it did know. Found in step 102 (`sincos` in `core/float/fix.t` works around it).
- The math functions of `f64`, quicker still: since step 107 they're 1.1 to 5.9 times glibc's.
  `asin` and `acos` take a square root and a division in a row, where Taylor polynomials around
  a table's points, as CORE-MATH's, need neither; `pow` takes `ln_core`, the double-double
  `ln`, where a `ln` within 2^-76 by a bigger table would do; `sinh` and `cosh` read two tables
  ("What it doesn't do" in `docs/107-math-speed-rest.md`).
- Ranges, what step 118 left out (`docs/118-inclusive-ranges.md`): `s.slice(a..=b)`, a
  second method or a trait both ranges have, as Rust's `RangeBounds`; and open ranges, `a..`,
  `..b` and `..=b`, as expressions, which patterns have. Once a program needs one.
- `split` as a bounded iterator: it gives one piece more than it finds separators, two more of
  an empty one, so its bound is what's left plus two, which could pass the greatest `usize` for
  all the checker knows. Owner: a string's length at most the greatest `isize`, Rust's rule
  for every value, as an axiom of `str::len`? (`docs/110-variant-values.md`.) The same for a
  list's would let `nn`'s `Seq` add its layers' weights in a measure, where today it keeps the
  sum in a field, added by `checked_add` (t-libs' `FRICTION.md`).
- `Self::V` in an impl of an enum, called or not, says "`E` has no method `V`": write the
  enum's name. Found in step 110.
- A lint for a closure that only makes a variant, `|e| E::Io(e)`, now that `E::Io` is the
  function (step 110); t-libs, t-fmt and the libraries have some.
- Several programs sharing modules: `t check part2.t` with a `mod inventory;` says a program
  with files of modules starts in `main.t`. A library package shares them today, by a path
  dependency and a `t.toml` for each program; a manifest naming several programs of one
  package, as Cargo's `[[bin]]`, wouldn't need one each (t-aoc26's `FRICTION.md`).
- `t test` of a program: run `main` with arguments and a file as its stdin, and compare what
  it prints, as t-aoc26's `tests/run.sh` does in bash.
- Invariants the checker guesses, of other shapes, once a program needs one ("What it doesn't
  do" in `docs/123-counts-inferred.md` and `docs/130-one-way.md`): a count across nested loops,
  bounded by the sum of the inner iterators' `most()`; a list pushed one value a value,
  `out.len() + it.most() == m₀`; two values a loop changes together, `i + j == n` or `best <
  j`; one-way guesses of a start nothing's known of; and `skip`'s law, what it starts with.
- Where a one-way guess falls, the loop's note could say which and where, as a count's does:
  today it says that facts from before the loop aren't assumed (`docs/130-one-way.md`). The first
  walk knows where each that falls the first time round fell (`Walk::ahead`); the others need the
  walk that refuted them kept.
- Laws for `count`: at most what a bounded iterator has left, and the `len` of an exact one
  (the same section).
- Ranges of other integer types as bounded iterators: of `u8`s, `u16`s, `u32`s, their signed
  types' and `isize`s, and a `RangeInclusive` of 8 or 16 bits, each an impl like
  `Range<usize>`'s, once a program needs one ("What it doesn't do" in
  `docs/124-ranges-bounded.md`).
- A law at one type of another package's generic impl: proved from what the method says, it
  needs no body, so it could be checked in any package that sees both impls (the same section).
- An effect a function has unless a bound holds, `with panic unless T: Small`: a closure in
  its body has its effects whatever the bound, an impl's own method in place of such a default
  is refused the effect rather than checked under the bound, and there's one bound, of a type
  parameter (not `Skip<I>`); see "What it doesn't do" in `docs/92-where-a-bound-holds.md`.
- An invariant where a bound holds (`docs/93-invariants-where.md`): a field's refinement with
  one part that always holds beside one that hangs on a bound, and the same on a variant's
  field or a parameter.
- Second walks only where they're needed: a body that only reads a struct with a conditional
  invariant needn't be walked again under the bound (perf; needs a sound split of reads from
  writes).
- More iterator laws: `zip`'s length (needs `J: ExactSizeIterator` in the law), `&mut I` as
  an `ExactSizeIterator` (measures through `&mut` are refused, `docs/86-trait-contracts.md`),
  laws of derived and built-in `Eq` (derive would write bodies that can be checked), and
  blanket impls of a law's trait, refused today whenever any impl of the other trait unifies.
- Conditions beside an effect parameter or associated effect (`with {e, panic if ..}`,
  refused today; a call would keep the rest of the callee's effects and drop only the
  condition's), and conditions on trait methods, inherited as contracts are.
- A `panic(..)` in a branch the facts rule out still counts as an effect unless the walk
  knows the branch is dead; excusing it needs a proof of `false` per site (measure the cost
  first).
- Closures never meet blanket impls over `Fn` bounds (`impl<F: Fn() -> u8> B for F`), once a
  use appears.
- Two restrictions #148 names: a projection of a type with a concrete head in a trait
  method's signature or a struct field doesn't see that item's bounds (`<W<T> as Go>::e`
  says "`W<T>` doesn't implement `Go`"), and `Self::e` in a `let`'s type in an impl's method
  says "unknown type `Self`".
- One copy of the program's impls: the checker's `Projections` keeps its own, kept equal to
  `Traits` by hand and an assertion (and `info.traits` for monomorphisation).
- A lifetime error names a lifetime implied by the one needed, not that one: `exprs(p: &mut
  Parser, close: Tok)` calling `expect(p, close)` says `close` must outlive `Parser`'s first
  lifetime, which follows from outliving its second, the one `expect` asks for.
- Patterns, once a use appears: consts of structs and enums (matching by structure), ranges of
  consts (`LO..=HI`), and `..` in slice patterns, which don't exist yet (see "What it doesn't
  do" in `docs/100-patterns.md`).
- A `let` with a written type declares what its value's type says, not what's written:
  `let mut b: Box<u8> = f()`, where `f` gives a `Box<{ x: u8 | x < 3 }>`, refuses `*b = 5`,
  though nothing else sees the box (retrospective 23).
- `Box<<D as Two>::Y>` is a syntax error, "expected `;`, found `<<`": a type's `<` followed by a
  qualified path's lexes as a shift, which Rust's parser splits. `Box< <D as Two>::Y>` works
  (retrospective 28).
- A type alias as a path in an expression: `type F = f64;` then `F::from_bits(b)` says an
  alias "can only be used as a type". Natural in float code written for one type.
- A multiply-then-divide whose quotient fits where the product doesn't, `n * (n + 1) / 2` of a
  `u64` near 2^32.5, as a checked function: t-aoc26's eighth day divides the even factor first.
  `u128` is deliberately missing (`docs/11-integers.md`), as the logic's constants are `i128`s.
- Messages: `&s[a..b]` of a slice says "expected `usize`, found `Range<usize>`", where
  `s.slice(a..b)` is the sub-slice (t-aoc26's eighth day); `greatest::<Self>()` in a signature
  says "unknown type `Self`"; `old(..)` deeper than what's kept says "could not be represented
  by the supported reasoning" instead of that what a parameter pointed to that deep isn't known;
  a scenario under nested projections lists every implied bound, eight times; the orphan error
  for `impl<T> lib::Tr for T` says "`T` is `core`'s"; a pattern in a `for` that can fail to
  match, `for (C, x) in a`, says "non-exhaustive `match`: `Option::Some(_)` not covered"; a
  function that says `with panic if n == 0` and calls an open bound's `F` is told to say `with
  {panic if n == 0, F::e}`, which is refused (a condition beside an effect parameter); `t check`
  with no file says "cannot read `check`"; a parameter's refinement naming a later parameter
  says "cannot find value `width` in this refinement", not that it names only the ones before it
  (t-aoc26's third day); a range of literals that nothing gives a type, `for _p in 0..3`, says
  to write `core::ops::Range::<i64>::new`, where `0usize..3` would do (t-aoc26's fifth day); a
  bound on a type that isn't a parameter, `where W<T>: Two`, says "unknown type `W`"
  (retrospective 28); a failed proof of a value a loop assigns before it reads it, as `j4 = j3`,
  says the assignment invalidated facts about its previous value, which no proof read, where it
  gave the loop's note before the first walk read at each loop's head what a guess could be of
  (0.138.2, `err_soundness_counts_chain.t`).
- A closure whose body only panics gives `!`, so where nothing says its result it doesn't meet
  `Fn()`: `S { f: || panic("x") }` then `s.go()` says "`S<{closure}>` doesn't implement `Go`"
  (0.111.0 too). Its result could be `()` where a bound wants one, and the message could say.
- `IntoIterator` for t-libs' `Grid` and `HashMap` and std's `Args`, so `for` takes them.
- `Map` and `Set`, once a program needs them: `range`, `retain`, iterators from both ends,
  and `iter_mut`, whose stack of `&mut`s into the tree T's loans can't say without `unsafe`
  ("What it doesn't do" in `docs/111-maps.md`). t-aoc26's seventh day wanted `iter_mut`, to
  divide every value of a map in place, and rebuilt the map instead.
- Doctests: the code in doc comments checked and run (`README.md`, Tests, calls them the
  natural next step).
- The test suite's speed. A pull request waited 15.5 to 19.7 minutes (#224 to #227, one round
  each, retrospective 30), `generated`'s job 14.7 of the last: its `math::math_f64_as_mpfr` ran 11
  of them, alone for the last 6.3, so since retrospective 30 `math` has `generated` to itself and
  every other family is in `generated_more`: 6.8 and 7.3 minutes on #228, which still waited
  19.3, for macOS (15.7: `compiled` 358 s, 126 on #227) and Ubuntu (13.7: the unit tests 460 s,
  346 on #227). Profile the compiled tests, run on every platform, and the unit tests, then
  `math_f64_as_mpfr` (the interpreter on the slow paths) and golden; then maybe tests
  split into those for every platform and those for the home server only (a forge decision
  first). `scripts/ci_times.py` shows where a run's time goes.
- Homebrew: `brew upgrade t` says there's no formula named `t`; check the tap's formula name.
- A look at the process for every project, in the owner's `CLAUDE.md`, with forge reporting
  CI times across repos, if t-lang's (each retrospective, in its `CLAUDE.md`) pays.
- Not decided, the owner's ideas for new programs: an embedded database (a B-tree over
  pages), an HTTP server (after an `Os` networking step), a graphical game (after C function
  pointers), compute shaders, a progress-bar library (once a T CLI needs one).
- Writing the compiler in T: not yet. First months without breaking changes to the core,
  checking about 10 times faster (the compiler is about 84,000 lines of Rust), and a seed in
  generated C to bootstrap from; t-fmt was the trial run, and it went well.

## Done

- Retrospective 30: nothing step 131 and 0.139.1 rest on broke (22,929 mutants against 0.138.2,
  deques and heaps of values of no size, 605 random loops run under the interpreter); but lemma
  O3 of `docs/130-one-way.md` was wrong, as the logic's 64 lemmas a proof can go to what a guess
  that fell said, and 2 of 1,500 random loops are refused that 0.139.0 took: kept for its speed
  and written down, its fix first under Now (`scripts/guess_loops.py`). `generated` has `math`
  alone, the critical path of every pull request.
- What step 130 still cost (0.139.1): a walk with guesses doesn't try again what the one before
  failed, and a counted variable is guessed one way with every other value, its wrong way dropped
  by the first walk's trial; 300 random loops check in 87 s, from 103 (0.137.0, 87), t-fmt's in
  839 ms, from 859, and two programs 0.139.0 refused are kept.
- Step 131 (0.139.0): queues, heaps and chains: `alloc::deque::Deque`, a ring buffer with both
  ends; `alloc::heap::Heap<P, V>`, least priority first, comparing priorities alone (the
  owner's three choices), replacing t-libs' `heap`; `Iterator::chain` and `core::iter::once`.
  `chain`'s bound would have left no adapter's items known: a rule takes it as harmless, as the
  method can't run the other iterator, and a closure kept in a sealed adapter asks it too, which
  it didn't. t-aoc26's tenth day uses all three (#225).
- One-way guesses that fall the first time round (0.138.2): the first walk tries the guesses a
  walk with them would make, from what it read at each loop's head and edge back, and walks again
  only where one's left or a count may be guessed. t-fmt's check 833 ms → 808 (0.137.0's 794),
  three nested enumerated loops 1.72 s → 1.05; what's kept is the same (#224).
- Retrospective 29 (0.138.1): a guard could point the reference a `match` finds what it matches
  through at another value, `r = b` in a guard of `match *r`, and the arm bound from that value:
  safe code read address 4096, since 0.137.0. The `match` holds a shallow borrow of each
  reference or box on the way, as rustc's fake borrows do. Nothing else in steps 129 and 130
  broke (30,310 mutants, 2,800 random one-way loops run under the interpreter); step 130's cost
  is under Now.
- Step 130 (0.138.0): what a loop keeps of what it lends. Each integer a loop changes, known as
  it starts, is guessed to only go up and to only go down, and kept where its body proves it (the
  owner's two choices); only the ways a failed proof takes, a counted variable's in a second
  stage. t-aoc26's eighth day checks with no invariant, t-fmt's check within 1% (#221).
- Step 129 (0.137.0): guards on `match` arms, a chain as an `if`'s, reading what the arm binds
  in place and changing nothing matched, a guarded arm covering nothing; and `&p` and `&mut p`
  of a reference in the type, binding by value below (the owner's four choices). t-aoc26's
  fifth and seventh days' patterns; t-fmt and the tree-sitter grammar read both (#220).
- A proof that fails past enumerated ranges (0.136.2): a product's lemma says the splits of
  the atoms it follows from, not all of its case's, so a case refuted with one skips its
  split's other cases; two enumerated loops in a range's loop check in 0.43 s, from 70; and
  Fourier–Motzkin hashes with `Fx`, half the time a run, the same cases every run (#218).
- Retrospective 28 (0.136.1): nothing steps 125 to 128 rest on broke (21,158 mutants against
  0.132.4; probes of lifetimes, overlap, cycles and refined items through equality bounds; 6,698
  programs renamed to T's words, which t-fmt formats as `t fmt` does). A measure's `if` is one
  disjunction, not two, so a proof that fails past ranges looks at a seventh of the cases; 0.136.0's
  pin bumps, which step 128 didn't open (#217).
- Step 128 (0.136.0): `(a..b).step_by(s)`, a `StepBy<T>` of any integer type, adding a step
  that must be more than 0 (the owner's choices), bounded at `usize`; and a `for` knows of a
  product what a `while` does, as a factor's bounds include those of the names its equations
  make it equal to, on a second try. t-aoc26's fourth day and the matmul tiles use it (#216).
