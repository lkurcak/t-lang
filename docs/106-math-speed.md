# Step 106: the math functions, quickly

Code: `core/float/math.t` (the quick paths: `exp_quick`, `exp2_quick` and
`ln_quick`, `trig_reduce_quick`, `sincos_quick` and
`trig_quick`, and at the end of the file those of `f32`), `mul_add` and
`fused` (`core/float.t`), `Float::mul_add` (`core/num.t`), the shim's
`t_fma_f64`, `t_fma_f32`, `t_fma_soft` and `t_fmaf_soft`
(`src/cgen/shim.h`) and `t_fma_find` (`src/cgen/hosted.h`), and
`floats::mul_add` (`src/interp/floats.rs`).

T's math functions are correctly rounded (docs/102-math.md): each gives
the float nearest the exact value, on every machine. Step 105 measured
them at five to seven times the C library's, which isn't correctly
rounded, and its `f32` ones at eight to fourteen. This step makes them
faster without changing an answer: a fused multiply-add, `mul_add`, which
programs can use too; and before each function's double-double path, a
quicker one that decides nearly every input.

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    // (1 + 2^-52)^2 less 1 + 2^-51: rounded twice, its last bit is lost.
    let a: f64 = 1.0000000000000002;
    out.line(&f"{a.mul_add(a, -1.0000000000000004)} {a * a - 1.0000000000000004}")?;
    // expect: 4.930380657631324e-32 0.0
    out.line(&f"{1.0f64.exp()} {0.5f32.ln()}")?; // expect: 2.718281828459045 -0.6931472
    Ok(())
}
```

## What 0.113.0 did

Nanoseconds a call, of 10 million calls summed (`bench/float/run.py
math`), on an AMD Ryzen 9 7950X, built as `t build` builds them, with
clang 23.1, and how many times glibc 2.44's:

| | 0.113.0 | glibc |
|---|---|---|
| `exp` | 19.5 (7.0) | 2.8 |
| `exp2` | 22.6 (7.5) | 3.0 |
| `ln` | 20.3 (7.0) | 2.9 |
| `log2` | 24.8 (7.8) | 3.2 |
| `sin` | 38.9 (5.3) | 7.3 |
| `cos` | 38.9 (5.3) | 7.4 |
| `tan` | 47.9 (6.4) | 7.5 |
| `atan` | 48.1 (7.2) | 6.7 |
| `pow` | 52.8 (6.8) | 7.8 |
| `tanh` | 35.1 (5.0) | 7.0 |
| `exp` of `f32` | 23.4 (8.1) | 2.9 |
| `ln` of `f32` | 22.8 (7.9) | 2.9 |
| `sin` of `f32` | 39.5 (13.6) | 2.9 |
| `cos` of `f32` | 39.5 (13.6) | 2.9 |
| `tanh` of `f32` | 35.6 (10.5) | 3.4 |

The double-double paths take each exact product as Dekker's, 17
operations, and add up every term in double-double, about 110 operations
with long chains, each waiting for the last. An `f32` ran its `f64`'s
path. A fused multiply-add for the products alone made `exp` 1.5 times as
fast, not 7: the rest was the double-double.

## `mul_add`

`x.mul_add(a, b)` is `x · a + b`, rounded once: IEEE 754's
fusedMultiplyAdd, a method of `Float`. It's more precise than `x * a +
b`, which rounds the product too, and it's the same on every machine, as
every operation of T's is. Of `p = a * b`, `a.mul_add(b, -p)` is the
product's rounding error, exactly, where it doesn't underflow.

Where it runs:

- **One instruction** where the machine has a fused multiply-add: every
  64-bit ARM and RISC-V one, and x86-64 ones since about 2013 (Intel's
  Haswell, AMD's Piledriver). Where the C compiler is told the target has
  one (`__FMA__`, as `-march=native` says), it's `__builtin_fma`; else, on
  x86-64, the hosted platform asks the processor once, before `main`
  (`cpuid`, and `xgetbv` for whether the system keeps the registers it
  uses), and a compiled program takes the instruction (`vfmadd231sd`) if
  it can.
- **In software** where it can't: exact, in integers (`t_fma_soft`), and
  about ten times slower, 18 ns against 1.6 in a chain of them. The C
  library's `fma` isn't used: the freestanding target has none, and on
  the others one implementation everywhere is simpler to trust.
- **In the interpreter and const eval**, the same algorithm in Rust
  (`floats::fma64`), so it doesn't hang on the C library of the machine
  the compiler runs on either.

## The machine's choice, and only core's

Core's math functions need exact products, `a · b` as `p + e`. With a
fused multiply-add, that's two operations, `p = a * b` and `e =
a.mul_add(b, -p)`; without one, `mul_add` is the software, and Dekker's
17 operations are far quicker. So `two_prod` asks `core::float::fused()`
which to take: whether `mul_add` is the machine's instruction where the
program runs. Both ways give the same `e`, exactly, so the choice changes
no answer, only how long it takes.

`fused` isn't exported, so no program can ask: a `with {}` function gives
the same answer on every machine, and one that could ask could tell
machines apart. The interpreter says `false`, so the tests run Dekker's
products there and the instruction compiled, on CI's machines, and each
must give MPFR's answers.

Everything else in core's math is the same arithmetic everywhere: a
polynomial is evaluated as products and sums each rounded once, never
fused where that's faster, so a value part way through a function is the
same in the interpreter and on any machine, not only its answer.

## Three tiers

Each function now has three ways to its answer, each of which says how
far it may be from the exact value, and gives an answer only if every
value that close rounds to the same float (lemma M2 of docs/102):

1. **Quick**, new: in `f64`, with one or two exact products, within about
   2^-63 to 2^-66 of the value. It can't tell when the exact value is
   that close to halfway between two floats: once in 690 calls of `exp`,
   in 1,370 of `ln`, in 650 of `sin` and `cos`, here.
2. **Double-double**, as before: within 2^-72 to 2^-81, which decides
   nearly all of those.
3. **Fixed point**, as before, to 288 bits and then 1056.

Each tier is right by itself, and the old two are unchanged, so the
quick one adds no way to be wrong: at worst it gives up.

The quick paths of `f64`:

- **`exp`** (and `exp2`, a copy of it): `x = k · ln 2 / 4096 + r`, so
  `|r|` is below 2^-13.5 and `e^r` is four terms of its series; `2^(k/4096)
  = 2^m · 2^(i/64) · 2^(j/4096)`, by two tables of 64, the step's
  `EXP2_FINE` and step 102's `EXP2`, multiplied with one exact product.
  Decided before it's scaled by `2^m`, where the value is from 1 to 2, as
  LLVM's libc does.
- **`ln`** (and `log2` and `log10`): `x = 2^e · m`, and `ln x = e · ln 2 -
  ln c + ln(1 + v)`, of a `c` near `1/m` from a table of 128 with 8 bits
  each, `LNQ`, so that `v = m · c - 1` is an `f64` exactly; `v^2` is one
  exact product, and the rest of the series in `f64`.
- **`sin` and `cos`**: `x` less the nearest multiple of π/2, in two parts
  exactly and two more in `f64`, below 2^20; then `r = j/64 + b`, by step
  102's table, and the series of `sin b` and `cos b` in `f64`; and only
  the one of them that's asked for.

An `f32`'s quick path is plain `f64` arithmetic, within about 2^-50 of the
value, which is so much closer than 24 bits need that it decides all but
about one call in ten million. `exp`, `exp2`, `exp_m1`, `sinh`, `cosh`
and `tanh` by one table of 64 and a series; `ln`, `log2`, `log10`,
`ln_1p` and `pow` by `LNQ`, whose `v` is exact here with no exact product,
of a significand of at most 45 bits; `sin`, `cos`, `tan`, `sin_pi` and
`cos_pi` by their series to `r^16`; `atan`, `asin`, `acos` and `atan2` by
`atan`'s table; `cbrt` by Newton's iteration for `u^(-1/3)`, which divides
only once, for its first guess; `hypot` as the square root of a sum of
exact squares; and `asinh`, `acosh` and `atanh` as `ln(1 + w)` of a `w`
that doesn't cancel, `1 + w` an exact two-sum `u + c` and `ln u` by `f64`'s
quick path.

Each series is evaluated in Estrin's order: terms in pairs, then pairs of
pairs, so that few operations wait for the one before, where Horner's
rule is a chain as long as the series. As the terms past the first are
small, their roundings are far below the last one's either way. In the
benchmark, `f32`'s `sin` took 9.6 ns by Horner's rule, working out both
series, and takes 6.8 by Estrin's, working out the one it needs.

## What 0.114.0 does

Nanoseconds a call, as above, and how many times glibc's: `pow(x, 1.7)`
of `x` from 0.001 to 1000, and the rest as `bench/float/math.t` says. Every
answer is the same as 0.113.0's, to the bit.

| | 0.113.0 | 0.114.0 | glibc |
|---|---|---|---|
| `exp` | 19.5 (7.0) | 4.4 (1.6) | 2.8 |
| `exp2` | 22.6 (7.5) | 5.3 (1.8) | 3.0 |
| `ln` | 20.3 (7.0) | 8.7 (3.0) | 2.9 |
| `log2` | 24.8 (7.8) | 10.6 (3.3) | 3.2 |
| `sin` | 38.9 (5.3) | 13.2 (1.8) | 7.3 |
| `cos` | 38.9 (5.3) | 13.3 (1.8) | 7.4 |
| `tan` | 47.9 (6.4) | 37.8 (5.0) | 7.5 |
| `atan` | 48.1 (7.2) | 33.8 (5.0) | 6.7 |
| `pow` | 52.8 (6.8) | 44.1 (5.7) | 7.8 |
| `tanh` | 35.1 (5.0) | 27.6 (3.9) | 7.0 |
| `exp` of `f32` | 23.4 (8.1) | 5.9 (2.0) | 2.9 |
| `ln` of `f32` | 22.8 (7.9) | 5.5 (1.9) | 2.9 |
| `sin` of `f32` | 39.5 (13.6) | 7.9 (2.7) | 2.9 |
| `cos` of `f32` | 39.5 (13.6) | 7.9 (2.7) | 2.9 |
| `tanh` of `f32` | 35.6 (10.5) | 8.6 (2.5) | 3.4 |

`tan`, `atan`, `pow` and `tanh` of `f64` have no quick path yet, and are
faster by the fused products alone. Built with gcc, the `f32` ones are
faster still (`sin` 6.1 ns), and the rest within a few percent.

## How it's checked

As every change to the math functions is (`CLAUDE.md`): every input of
each `f32` function against MPFR (`scripts/math/check.sh <fn> f32 all`),
four billion each, and millions of each `f64` one, at random bits, over
ranges, and near the edges each path has (within 2^-8 of 1 for `ln`,
near multiples of π/2 for `sin` and `cos`); each both ways,
`T_LANG_CFLAGS=-DT_FMA_SOFT` for Dekker's products and the software
`mul_add`. CI's math vectors (`tests/math/vectors.txt`) gain an input in
each interval of each table the quick paths use, so an entry wrong in its
last bit is caught; they run in the interpreter, Dekker's way, and
compiled, by the instruction.

`mul_add` is checked against the machine's own instruction, which Rust's
`mul_add` is on Linux: 80 million cases of the interpreter's software
once, of random bits, sums that cancel to the product's rounding error,
products near the least normal and the greatest finite; and in CI, a
generated family of the same kinds, run in the interpreter, compiled,
and compiled with the shim's software (`T_FMA_SOFT`).

## Why it's sound

- **F1 (`mul_add` in software).** Of finite nonzero `a`, `b`, `c`, each is
  `±m · 2^e`, and the product of the significands, of at most 106 bits,
  is exact in 128. Each part is shifted to put its top bit at bit 125,
  so the product's lowest 20 bits are 0 and the addend's 73; the lesser
  is shifted to the greater's exponent and *jammed*, its lowest bit set
  if any bit shifted out was. Jamming happens only when the lesser was
  shifted by more than 20, so the sum's top bit is at 124 or above and at
  least 71 bits are rounded off; the jammed sum is odd where it isn't
  exact, and within 1 of the exact sum, so no point rounding decides at,
  each even, lies between them, and they round alike. The rounding is to
  53 bits, or at 2^-1074 below the least normal, ties to even, with an
  infinity past the greatest. Of a zero or non-finite input the product
  is exact and `a * b + c` is the answer, but of an infinite `c` and a
  finite product, `c`, and of a zero `c`, the product rounded once, of its
  own sign. An `f32`'s product is exact as an `f64`, and its sum with `c`
  is rounded to odd there, then to nearest at 24 bits, which is the
  nearest of the exact sum, as 53 is at least 24 + 2 (Boldo and
  Melquiond).
- **F2 (the choice).** `fused()` is the same all of a run: the platform
  sets it before `main`, from what the processor and system say, and
  nothing sets it again. Both ways of `two_prod` give `e = a · b - p`
  exactly where its callers call it, of products that neither overflow
  nor underflow (each says so), so no value differs. Dekker's product is
  exact there (Dekker, 1971); `a.mul_add(b, -p)` is the exact difference
  rounded once, and the difference is an `f64`. Until 0.115.1 one caller
  didn't keep to it: `pow`'s `y ln x`, of any `y`, where an answer only
  read the low part in range; retrospective 22's probe of every call found
  it, and the different low parts were never read.
- **Q1 (`exp`).** The quick path is within 2^-63.3 of `e^x / 2^m`, a value
  from 1 to 2, below the 1.5 · 2^-63 it tests with: `r` is within 2^-66.4
  of `x - k · ln 2 / 4096` (2^-65.9 of `exp2`'s), as taking `k · C1` from
  `x` is exact and the rest is rounded once; times `th`, below 2; and the
  roundings of `p`, of `th · p` and of the sum, each within 2^-65.4; the
  series' tail is below 2^-74 and the tables' product within 2^-103.
- **Q2 (`ln`).** Within 2^-66 of the result, tested with 2^-64: `v` is
  exact, as `m · c` has at most 53 bits, its last at 2^-60, and `|v|` is
  at most 2^-7. Where `c` is 1 and `e` 0, the result is `v - v^2/2`,
  exact as `h + l`, and `v^3 T(v)`, within `5 · 2^-53` of itself, which
  is at most `v^2/3` of `v`; elsewhere `|ln x|` is at least 2^-8 and
  `|v|^3` at most 2^-16 of it (both worked out over the table's
  intervals), and the sums of `e · ln 2`, `-ln c` and `h` are exact, each
  less than the one before.
- **Q3 (`sin`, `cos`).** Within 2^-65.3 of the result, tested with 2^-63:
  `r` within 2^-101, at least 2^-20 (else it gives up), so within 2^-81
  of itself; `b` exact; the series' tails below 2^-74; and of `j = 0` the
  result is `sin b` or `cos b` with `m` and `d` within 2^-67.6 and 2^-68,
  and else `sin a + cos a · bh`, the product exact, plus terms each
  within 2^-68 of `sin a`, which is at most twice the result (and the
  same of `cos r`, of a `cos a` above 0.69).
- **Q4 (`f32`).** Each says its bound beside it, at most 2^-49.8 (but
  `pow`'s, 2^-43.4), and tests with a margin of at least two (2^-48;
  2^-50 of `exp` and `exp2`; 2^-42 of `pow`). `decide32` rounds the ends
  of the interval to `f32`s, so subnormal results are decided too. Every
  input of each one-argument function gives MPFR's answer, so what the
  bounds claim is also what all four billion do.

The tiers below each are as docs/102 and docs/103 say, M1 to M6, and the
quick paths give way to them, so those lemmas hold of every input the
quick paths don't decide.

## What it doesn't do

- **Quick paths of the other `f64` functions.** `tan`, `exp_m1`, `ln_1p`,
  `pow`, `sinh`, `cosh`, `tanh`, the inverse functions, `cbrt`, `hypot`,
  `sin_pi` and `cos_pi` still go the double-double way, faster by the
  fused products alone. Each needs a quick path and an error bound of its
  own, as `exp`'s and `ln`'s here.
- **Fused polynomials.** A machine with a fused multiply-add could
  evaluate each series in half the operations; but then a value part way
  through would differ from the interpreter's and from other machines',
  and the error bounds would have to hold of both ways. Exact products
  are the one place the two ways give the same value.
- **One copy for each kind of machine.** The choice is made at each
  exact product, a well-predicted branch, rather than once per function
  by compiling it twice. A build for machines that have a fused
  multiply-add (`T_LANG_CFLAGS=-mfma`) is 2 to 12% faster here, `ln` 7.8 ns
  against 8.7, as it also gets AVX's three-operand instructions
  everywhere.
- **As fast as the C library's.** With quick paths, the `f64` functions
  are 1.5 to 3.3 times glibc's, near what CORE-MATH and LLVM's libc
  report of theirs, and the `f32` ones 2 to 2.7 times. glibc's aren't
  correctly rounded, so they can stop sooner: one rounding test, and a
  bound of 2^-50 and up, is the price of the same answer everywhere.

## Decisions

- **D1 (owner's): `mul_add` is exported**, a method of `Float`: one
  rounding, the same answer everywhere, the instruction where there is
  one. Rather than core's alone for now, or a `mul_add` that may fuse or
  not (Julia's `muladd`), whose answer would depend on the machine.
- **D2 (Claude's): the machine's choice is core's alone**, made where
  either way gives the same value, an exact product; so no program can
  tell machines apart, and no answer, nor any value on the way, depends
  on which was taken.
- **D3 (Claude's): a quick tier before the old ones**, rather than a
  faster double-double path: the old paths stay as they were checked,
  and each quick one adds a bound and its test, which may only give up.
- **D4 (Claude's): `T_FMA_SOFT`**, a C macro, rather than a switch of `t`'s,
  for checking the way a machine without a fused multiply-add goes:
  it's for tests, and `$T_LANG_CFLAGS` passes it.

## Exercises

1. `a.mul_add(b, -(a * b))` is `a · b`'s rounding error. Find `a` and `b`
   whose error isn't exact, and say why.
2. `exp_quick` decides before scaling by 2^m. Why couldn't it decide after,
   where the result is subnormal?
3. Why must `LNQ`'s `c` have at most 8 bits, and what would 9 cost?
4. `two_prod` asks `fused()` at every exact product. Why may it, though
   `fused()` is different on different machines?

## Reading

- Sylvie Boldo and Guillaume Melquiond, *Emulation of FMA and
  correctly-rounded sums: proved algorithms using rounding to odd*
  (IEEE Transactions on Computers, 2008).
- T. J. Dekker, *A floating-point technique for extending the available
  precision* (Numerische Mathematik, 1971).
- Alexei Sibidanov, Paul Zimmermann and Stéphane Glondu, *The CORE-MATH
  project* (ARITH 2022): correctly rounded functions as fast as the
  usual ones.
- LLVM's libc, `libc/src/math/generic/exp.cpp`: a quick path decided in
  `[1, 2)` before scaling.
- musl's `src/math/fma.c`: a fused multiply-add in integers.
