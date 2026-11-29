# Step 105: how fast floats run

Code: `bench/float/` (each benchmark in T, Rust and C, and `run.py`,
which builds, checks and times them), `cgen::compile` and `c_compiler`
(`src/cgen.rs`: `-O3`, and clang if there's one), `Options::release` and
`Gen::proved_check` (the checks a release build leaves out), the shim's
`T_COLD`, its checked arithmetic and its conversions of integers to
floats (`src/cgen/shim.h`), and `--release` (`src/main.rs`).

Before T has a matrix library, this step measured how fast its float code
runs once compiled: six benchmarks, written the same way in T, in Rust and
in C, on one machine. Rust is the fair comparison, as it has T's float
rules: each operation rounded once, no `a * b + c` fused into one
rounding, no sums reordered, no fast-math. C is compiled as T compiles
its C. Then it fixed what the numbers showed. A T program now runs as
fast as Rust's on each of them, within 10%, but the math functions,
which are T's own and five to seven times slower than the C library's;
built `--release`, the multiply in tiles is faster than Rust's.

```text
$ t build --release spectral.t   # leaves out the checks of what was proved
$ bench/float/run.py              # every benchmark, every build
```

## The benchmarks

| Benchmark | What it does |
|---|---|
| `nbody` | The Benchmarks Game's n-body: five bodies of the solar system, 20,000,000 steps |
| `spectral` | The Benchmarks Game's spectral-norm, n = 4000: an element of the matrix is a division of a product of indices |
| `mandelbrot` | The Benchmarks Game's mandelbrot, counting the points of 4000 by 4000 that stay |
| `dot` | A dot product of 4096 `f64`s, 200,000 times, summed in order |
| `matmul naive` | 800 by 800 matrices, each element a row times a column |
| `matmul tiled` | The same in tiles of 64 by 64, so what's read stays in the cache: each element the same sum, in the same order |
| `math` | 10,000,000 calls each of `exp`, `ln`, `sin` and `tanh` |

Each prints its answer, and `run.py` stops unless every build of a
benchmark prints the same, to the bit: none reorders a sum, so all must.
Times are the least of five runs, on an AMD Ryzen 9 7950X with gcc 16.2,
clang 23.1 and rustc 1.102.

## What 0.112.1 did

Seconds, and how many times Rust's:

| | T | C, as T compiles it | Rust |
|---|---|---|---|
| nbody | 1.016 (1.51) | 1.018 (1.51) | 0.674 |
| spectral | 1.740 (2.45) | 0.671 (0.95) | 0.709 |
| mandelbrot | 0.827 (1.02) | 0.814 (1.01) | 0.810 |
| dot | 0.551 (1.00) | 0.549 (1.00) | 0.549 |
| matmul naive | 0.350 (1.00) | 0.344 (0.98) | 0.350 |
| matmul tiled | 0.242 (2.49) | 0.082 (0.85) | 0.097 |
| math exp | 0.202 (7.11) | 0.028 (0.98) | 0.028 |
| math ln | 0.215 (7.39) | 0.030 (1.03) | 0.029 |
| math sin | 0.498 (6.73) | 0.075 (1.01) | 0.074 |
| math tanh | 0.353 (5.08) | 0.065 (0.94) | 0.069 |

`t build` compiled with `cc`, gcc here, at `-O2`. What each row shows:

- **n-body**: T is C, and both are 1.5 times Rust. clang at `-O3`
  unrolls the loops over five bodies and keeps them in registers, as
  rustc's LLVM does; at `-O2` it doesn't, and gcc doesn't at either.
- **spectral-norm**: an element of the matrix is `1.0 / (((i + j) * (i
  + j + 1) / 2 + i + 1) as f64)`, in a function of its own. Nothing proves
  the arithmetic doesn't overflow, so each operation is checked, and
  each check calls a function that stops the program. At `-O2`, gcc
  inlines only the smallest functions that aren't said to be `inline`,
  so the element's function stayed a call, and the sum around it was
  kept in memory across it. clang at `-O2` didn't inline it either, and
  did worse, 3.0 seconds. At `-O3` both inline it.
- **mandelbrot, dot, matmul naive**: the same everywhere. The dot product
  adds in order, as IEEE 754 and every one of the languages say, so each
  add waits for the one before: no compiler may vectorise it, as that
  would add in another order.
- **matmul tiled**: each index, `i * n + j`, is proved in range, and a
  compiled program checked it again anyway, as a bug of the checker's
  mustn't become a memory error (C3 of docs/33-c-backend.md). That one
  branch in the innermost loop kept it from being vectorised: gcc keeps
  even `if (..) __builtin_unreachable()` as control flow until after it
  vectorises, and at `-O2` its cheap cost model won't version a loop for
  aliasing either. Clamping the index instead of checking it was slower.
- **math**: T's functions, correctly rounded, against the C library's,
  which aren't quite. T's take each exact product as Dekker's 17
  operations, where a fused multiply-add is one, and an `f32` runs its
  `f64`'s path.

`-march=native` changed nothing: without `mul_add` there's little for
AVX to do. And `-O0` is no debug level for T: its C is MIR, a statement
at a time, with small functions everywhere, and runs 40 to 280 times
slower (n-body 121 seconds).

## What changed

- **`-O3`** (D2), as Rust's release builds are.
- **clang** (D1), if `$CC` isn't set and there's one on the `PATH`; else
  `cc`, as before. It builds T's C faster than gcc does (t-fmt's `t build`
  14.9 seconds, against gcc's 19.4 at `-O3` and 15.5 at `-O2`), and its
  code is faster: gcc's n-body is still 1.5 times Rust's, as its C is.
- **Debug and release builds** (D3). A debug build, the default, checks
  again what the checker proved of an intrinsic's arguments: that an
  index is in range, and the lengths of a split and of a copy. A release
  build, `--release`, leaves those out. Both are `-O3`.
- **The shim**, with the same meaning, has less in the way: what stops
  the program is `cold` and never inlined, so a function that may panic
  is still small enough to inline; `+`, `-` and `*` are checked by the
  compilers' `__builtin_add_overflow` and its kin, where a signed `*`
  divided to check before; and an integer at most 2^53 either way (2^24
  for an `f32`), which is a float exactly, converts with one comparison
  and one instruction, where an unsigned one took a dozen on x86-64.

## What 0.113.0 does

Seconds, and how many times Rust's:

| | T | T, `--release` | T, gcc | T, gcc, `--release` | Rust | C, clang | C, gcc |
|---|---|---|---|---|---|---|---|
| nbody | 0.687 (1.03) | 0.686 (1.03) | 1.012 (1.51) | 1.011 (1.51) | 0.669 | 0.678 (1.01) | 0.942 (1.41) |
| spectral | 0.681 (0.97) | 0.704 (1.00) | 0.724 (1.03) | 0.723 (1.03) | 0.702 | 0.700 (1.00) | 0.662 (0.94) |
| mandelbrot | 0.808 (1.00) | 0.809 (1.00) | 0.815 (1.01) | 0.814 (1.01) | 0.806 | 0.804 (1.00) | 0.812 (1.01) |
| dot | 0.549 (1.00) | 0.549 (1.00) | 0.551 (1.00) | 0.549 (1.00) | 0.549 | 0.549 (1.00) | 0.549 (1.00) |
| matmul naive | 0.356 (1.02) | 0.339 (0.97) | 0.362 (1.04) | 0.344 (0.98) | 0.350 | 0.338 (0.97) | 0.344 (0.98) |
| matmul tiled | 0.106 (1.10) | 0.081 (0.84) | 0.247 (2.55) | 0.081 (0.83) | 0.097 | 0.077 (0.79) | 0.069 (0.72) |
| math exp | 0.197 (6.89) | 0.196 (6.86) | 0.185 (6.49) | 0.181 (6.35) | 0.029 | 0.028 (0.97) | 0.028 (0.97) |
| math ln | 0.201 (6.82) | 0.199 (6.76) | 0.190 (6.46) | 0.189 (6.42) | 0.029 | 0.029 (1.00) | 0.030 (1.03) |
| math sin | 0.423 (5.77) | 0.422 (5.75) | 0.414 (5.64) | 0.416 (5.67) | 0.073 | 0.074 (1.00) | 0.074 (1.01) |
| math tanh | 0.355 (5.09) | 0.354 (5.07) | 0.333 (4.77) | 0.333 (4.78) | 0.070 | 0.070 (1.00) | 0.065 (0.93) |

`t build` is the first column now. Under gcc, n-body is still 1.5 times
Rust's, as gcc's C is, and the tiled multiply is 2.6 times unless it's
built `--release`.

The matrices are 800 by 800, not 768 or 1024, as a row of those is a
multiple of 2048 bytes. The naive multiply reads a column, a line of
the cache for each element, and the L1 cache keeps a line in the set its
address names modulo 4096: a column 6144 or 8192 bytes a row falls in
two sets of it, or one, and every read misses. At 768 the naive multiply
took 0.86 seconds, more than at 800, and at 1024 5.8; rows padded by 8
elements, the same arithmetic, took 0.30 and 0.71. Starved like that,
which build was faster flipped with the size, as tiny differences in how
many reads overlap decide it: at 768, the debug build was 20% faster
than the release one, though its loop does more, two compares an
element, and at 640, 700 and 1000 the release one was faster. Nothing
in the code generator can fix it, nor need: a matrix library pads its
rows, or works in tiles, which read along them.

## Debug and release

A release build trusts the checker: where it proved an index is in
range, the C doesn't look. So a loop over computed indices, a matrix's
`i * n + j`, can be vectorised. The proof is what a function like `at`
gives, whose parameters say what it needs:

```rust
/// The element in row `i`, column `j` of `m`, `n` by `n`, row by row.
fn at(
    n: usize,
    m: { m: &[f64] | m.len() == n * n },
    i: { i: usize | i < n },
    j: { j: usize | j < n },
) -> f64 with {} { m[i * n + j] }

/// The sum of the elements on the diagonal.
fn trace(n: usize, m: { m: &[f64] | m.len() == n * n }) -> f64 with {} {
    let mut t = 0.0;
    for i in 0..n {
        t = t + at(n, m, i, i);
    }
    t
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let m = [1.0, 2.0, 3.0, 4.0];
    out.line(&trace(2, &m))?; // expect: 5.0
    Ok(())
}
```

In a debug build, `m[i * n + j]` is `if (k >= len) t_bug("index out of
range")` and the read; in a release one, the read. Every other line of
the C is the same.

Unlike Rust's two builds, which differ in what `+` does when it
overflows, T's mean the same: a program the checker is right about does
exactly the same either way. They differ only where the checker is
wrong. There a debug build stops, with an internal error, as a bug of the
checker's is no panic; a release one reads or writes where it shouldn't,
which is undefined behaviour. `t run --interp` still checks every proof,
at every step.

An `unsafe` block's obligations are checked in both: they're the
programmer's promise, not the checker's proof. Checking them, in a loop
that indexes a `List`, cost nothing measurable with clang, and 5% with
gcc.

## Why it's sound

- **R1 (release).** A release build's C is a debug build's without the
  lines `proved_check` writes, and only those (a test of the command
  line compares them line by line). Each such line's condition is the
  negation of an intrinsic's refined parameter, which the checker proved
  at every call: `i < self.len()` of `index`, `mid <= self.len()` of a
  split, `src.len() == self.len()` of `copy_from_slice`. So for every
  program the checker is right about, none of them is ever true, and
  leaving it out changes nothing the program does.
- **R2 (the shim).** `cold` and `noinline` change where code goes, not
  what it does. `__builtin_add_overflow(a, b, &r)` is defined, for any
  operands, as the exact result, stored in `r` modulo its type's range,
  and whether it fitted, which is what the old helpers tested before
  computing. Every integer of magnitude at most 2^p is a float of `p`
  bits of significand exactly, so `(double)(int64_t)n` of one is the
  same number, and the rest go the old way. The generated `overflow`
  family checks `+`, `-` and `*` of every integer type at the edges of
  its range, compiled and interpreted, against `i128`; the float
  conversions family checks `as` at 2^p and its neighbours.
- **R3 (`-O3`, clang).** The C has no undefined behaviour at any level
  (C2 of docs/33-c-backend.md) and is given `-ffp-contract=off`, so every
  float operation is rounded once (F7 of docs/101-floats.md): any
  compiler that implements C11 and the builtins computes what it says,
  at any level.

The corpus runs both kinds of build: the differential tests compile
each program as a release build, and the freestanding ones and compiled
`t test` as debug builds. So the sanitizers' run, which stops at the
first out-of-bounds access, sees the kind where a wrong proof would be
one.

## What it doesn't do

- **The math functions** are still five to seven times the C library's.
  A `mul_add`, one rounding, would make each exact product two
  operations instead of 17; but x86-64's baseline has no fused
  multiply-add, so it needs a choice at run time, or of the machine to
  build for. And an `f32` could have a path of its own, checked on every
  input, as step 102's are.
- **Sums in another order.** A sum in order is a chain of adds, each
  waiting for the last, in every language. One that vectorises adds in
  another order, which has to be said: "Fast floats" in `BACKLOG.md`.
- **Indices in three loops.** `a[i * n + k]` is proved inside two nested
  `for` loops, but not three, where the solver says "the proof exceeded
  the solver's checked integer arithmetic range"; a function whose
  parameters say the bounds, as `at` does, is proved anywhere.
- **`step_by`.** A range has no `step_by`, so the tiles' loops are
  `while`s.

## Decisions

- **D1 (owner's): clang, if there's one**, when `$CC` doesn't say, and
  else `cc`. Faster builds and faster code on Linux, and what `cc` is on
  macOS anyway. The C means the same to either, so a program does the
  same whichever compiles it; one job of CI keeps gcc.
- **D2 (Claude's): `-O3`**, rather than `-O2`. Nothing ran slower, the
  differential tests took as long, and clang builds as quickly at `-O1`,
  `-O2` or `-O3`. docs/44's one compiled program, not a debug one and a
  release one, still holds of optimisation: `-O0` is too slow to be one.
- **D3 (owner's): debug and release builds**, debug by default, for `t`,
  `t run`, `t build` and `t test`; `--release` leaves out the checks of
  what the checker proved, and nothing else. Safe unless asked: the
  default costs about a third on a loop over computed indices under
  clang (0.106 seconds to 0.081), and nothing elsewhere. Rather than keeping the checks always (C3
  as it was), or leaving them out always.
- **D4 (Claude's): left out, not assumed.** A release build drops the
  check rather than telling the C compiler it holds
  (`__builtin_unreachable`): that was enough to vectorise, gcc keeps an
  assumption as control flow, and on a wrong proof an assumption lets
  the compiler delete other code too.
- **D5 (Claude's): what to compare with.** Rust, as it has T's float
  rules, and C compiled with T's flags, as the same compiler's ceiling;
  never fast-math, which would give other answers.
- **D6 (owner's, after the step): `--release` is never fast-math.** It
  trusts what the checker proved, and nothing else, so a release build of
  a program the checker is right about gives a debug build's answers, on
  every machine. Fast-math would change the answers of right programs, by
  reordering sums and fusing products, and, assuming no NaN, could delete
  the range check of `x as usize`. Faster floats come from code that says
  them, `mul_add` and sums in a fixed order, the same in every build.
- **D7 (owner's, after the step): the C library is for the operating
  system, and for what's specified exactly.** A compiled program calls it
  to read and write, allocate, take the time and start threads, and may
  let it do what every correct implementation does to the bit, as
  `memcpy` does, or `sqrt`. What leaves room, the math functions and a
  float's digits, is T's own, so it's the same everywhere. Only the
  freestanding target has no C library: on macOS and Windows the system's
  library is the way to the operating system, as Go found on macOS.

## Exercises

1. Why can't any of the three compilers vectorise `dot`? Write it with
   four sums, of every fourth product, added at the end. Does it give the
   same answer? Would it on every input?
2. `t_u_to_f64` converts at most 2^53 in one instruction. Why is 2^53 + 1
   not an `f64`, but 2^53 + 2 one?
3. In `spectral`, why is `a(i, j)`'s `as f64` checked? What would let the
   checker prove it can't panic?
4. A program prints one thing built for debug and another built
   `--release`. What does that say, and where would you look first?
5. The naive matrix multiply was as fast with its checks as without.
   Why does a check stop the tiled loop from being vectorised, and not
   the naive one?

## Reading

- The Computer Language Benchmarks Game: n-body, spectral-norm and
  mandelbrot, and their rules.
- T. J. Dekker, *A Floating-Point Technique for Extending the Available
  Precision* (1971): the exact product in 17 operations.
- Kazushige Goto and Robert van de Geijn, *Anatomy of High-Performance
  Matrix Multiplication* (2008): why tiles.
- GCC's manual, `-fvect-cost-model`: the cheap model at `-O2`, and what
  it won't do.
- Rust RFC 3514, *Float semantics*: Rust's float rules, which T's are.
