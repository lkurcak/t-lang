# Step 107: the rest of the math functions, quickly

Code: `core/float/math.t`, each function's quick path before its
double-double one: `tan_quick`, `sincos_quick2` and `dd_div_quick`;
`pi_quick`, of `sin_pi` and `cos_pi`; `ln1p_quick2`, `atanh_quick`,
`ln_hyp_quick` and `ln_big_quick`, of the functions made of `ln`;
`em1_quick`, `exp_pm_quick`, `exp_scaled_quick` and `exp_quick2`, of those
made of `exp`, and `pow`; `atan_quick`, `asin_quick` and `atan2_quick`;
`cbrt_quick`, with its table `CBRTQ` (scripts/math/tables.c `cbrt_quick`);
and `hypot_quick`. And a fix to `sincos_core`, which `tan` divides by.

Step 106 gave seven of the `f64` functions, and every `f32` one, a quick
path: a first try in `f64`, with an exact product or two, that decides
nearly every input and otherwise gives way to the double-double path,
which is as it was (docs/106-math-speed.md). This step does the same for
the other eighteen `f64` functions: `tan`, `exp_m1`, `ln_1p`, `pow`,
`sinh`, `cosh`, `tanh`, `asin`, `acos`, `atan`, `atan2`, `asinh`,
`acosh`, `atanh`, `cbrt`, `hypot`, `sin_pi` and `cos_pi`. Each is still
correctly rounded.

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    // 0.110.0 to 0.114.0 gave 0.007207364224163218, a bit too little.
    let x: f64 = 0.007207239429900758;
    out.line(&f"{x.tan()}")?; // expect: 0.007207364224163219
    out.line(&f"{1.0f64.tan()} {0.25f64.sin_pi()} {2.0f64.cbrt()}")?;
    // expect: 1.5574077246549023 0.7071067811865476 1.2599210498948732
    out.line(&f"{3.0f64.hypot(4.0)} {2.0f64.pow(0.5)} {1e-10f64.exp_m1()}")?;
    // expect: 5.0 1.4142135623730951 1.00000000005e-10
    Ok(())
}
```

## What 0.114.0 did

Nanoseconds a call, of 10 million calls summed (`bench/float/run.py
math`), on an AMD Ryzen 9 7950X, built as `t build` builds them, with
clang 23.1, and how many times glibc 2.44's:

| | 0.114.0 | glibc |
|---|---|---|
| `tan` | 42.3 (5.6) | 7.5 |
| `exp_m1` | 16.8 (2.7) | 6.2 |
| `ln_1p` | 19.2 (3.5) | 5.5 |
| `pow` | 44.4 (5.7) | 7.8 |
| `sinh` | 34.4 (5.3) | 6.5 |
| `cosh` | 33.8 (5.2) | 6.5 |
| `tanh` | 27.7 (4.0) | 7.0 |
| `asin` | 49.8 (13.5) | 3.7 |
| `acos` | 50.0 (12.5) | 4.0 |
| `atan` | 33.8 (5.0) | 6.8 |
| `atan2` | 38.3 (4.0) | 9.5 |
| `asinh` | 55.5 (7.3) | 7.6 |
| `acosh` | 35.2 (4.6) | 7.6 |
| `atanh` | 41.9 (5.7) | 7.3 |
| `cbrt` | 25.2 (3.3) | 7.7 |
| `hypot` | 10.0 (2.1) | 4.8 |
| `sin_pi` | 29.9 (3.4) | 8.8 |
| `cos_pi` | 29.4 (3.5) | 8.4 |

Each went the double-double way, made faster in 0.114.0 by the fused
multiply-add's exact products alone: chains of double-double operations,
about a hundred of them, each waiting for the one before, and for
`asin`, `acos` and `cbrt` several divisions in a row.

## The quick paths

Each is built from step 106's: the reductions and tables of `exp_quick`,
`ln_quick` and `sincos_quick`, and the tables of steps 102 and 103.

- **`tan`** is `sin r / cos r`, or `-cos r / sin r`, both of `sin`'s quick
  path at once, `sincos_quick2`, normalized, and divided by
  `dd_div_quick`: one division, for `1 / d`, which the numerator is
  multiplied by and then what that leaves over, exactly, too.
- **`sin_pi` and `cos_pi`** reduce `x` exactly, as before (lemma S1 of
  docs/103-more-math.md), then take `sincos_quick` of `πr`, an exact
  product and a rounded one.
- **`ln_1p`** is `ln_quick`'s series of `x` itself below 2^-7, and else
  `ln u + c/u`, of `1 + x = u + c` exactly. **`atanh`** is its own series
  below 2^-8, and else `ln(1 + w) / 2`, `w = 2a / (1 - a)` in
  double-double. **`asinh` and `acosh`** are `ln(a + sqrt(a^2 ± 1))`, the
  root in double-double by a step of Newton's whose division doesn't wait
  for the root, `(q - r^2) · (0.5 / q) · r`: one formula from 2^-26 to
  2^28, as the sum's error is absolute and the result at least 2^-26.5;
  above 2^28, `ln a + ln 2 ± 1/4a^2`.
- **`exp_m1`** below 1, and **`sinh`** below 1 as `(M(a) - M(-a)) / 2`,
  take `em1_quick`, `M(x) = e^x - 1` from `exp_quick`'s tables, but with
  `r` and `e^r - 1` in double-double, as it's `2^m · T - 1` that's
  rounded, and near 0 it cancels: within 2^-75.3. `M(a)` and `M(-a)` have
  opposite signs, so their difference doesn't cancel.
- From 1 on, where `e^x - 1` cancels by less than a factor of 1.6,
  **`exp_m1`**, **`tanh`**, as `(A - 1) / (A + 1)` of `A = e^2a`, and
  **`sinh`**, as `(e^a - e^-a) / 2`, take `exp_quick`'s value, not yet
  decided, and **`cosh`**, `(e^a + e^-a) / 2`, does everywhere. `e^a` and
  `e^-a` share their reduction, which is the same negated, and differ in
  their tables. From 37 on, `sinh` and `cosh` are `e^a / 2`, decided as
  `e^a` is.
- **`pow`** is `exp_quick2` of `y ln x`, `exp_quick` of a double-double,
  and `ln x` by `ln_core`, the double-double `ln`, as `y ln x` must be
  within 2^-71.5 of itself where it's up to 708.
- **`atan`, `atan2`, `asin` and `acos`** are `atan(n / d)` of two
  double-doubles, `atan c + atan u`, `c = j/64` from step 103's table, but
  `u = (n - c d) / (d + c n)`, so `n / d` itself needn't be a
  double-double, only near enough to choose `j` by: `t`, the numerator
  times a reciprocal worked out beside the square root, in `asin`. Of
  `atan`, `n = a`, `d = 1` up to 1, and `n = 1`, `d = a` beyond; of
  `asin` and `acos`, `a` and `sqrt(1 - a^2)`; of `atan2`, the arguments,
  scaled to within 60 of each other's exponents, as `atan2_core` does.
- **`cbrt`** is `2^k · 2^(r/3) · cbrt(1/c) · cbrt(1 + v)`, of
  `ln_quick`'s `c` and `v = m · c - 1`, exact and at most 2^-7: a new
  table of `cbrt(1/c)`, 128 double-doubles, and the series of `cbrt(1 +
  v)` to `v^8`, its first term exactly, as an exact product by 1/3.
  Before, its double-double path took five steps of Newton's, each with a
  division.
- **`hypot`** of arguments whose squares are exact as two `f64`s, from
  2^-450 to 2^500, the greater, is the root of their sum in double-double,
  as `asinh`'s, and decided within 2^-98: it was most of the way there
  already, but split and scaled every input and divided after the root.

## A bug in `tan`

The quick `tan` divides by `cos r`, and the first try of it was wrong
on most inputs: `sincos_quick` gives `cos r` as `hi + lo` whose `lo`
holds the series past `b`, up to 2^-15 of it, and a double-double
quotient divides what's left over by the denominator's `hi` alone. So
`tan_quick` normalizes first. The double-double path's `tan` turned out
to have the same flaw where `sincos_core`'s table isn't used, within
1/128 of a multiple of π: there its `cos b` was `1 - b^2/2` with `b^4/24`
in the low part, up to 2^-32.6, so `dd_div` was off by that much squared,
2^-65.2, far past the 2^-74 `tan` decided with. So from 0.110.0 to
0.114.0 `tan` was a bit off on about one input in 45,000 within 1/128 of 0,
one in 12,000 from 0.006 to 1/128, where `b^4` is greatest, as the example
above shows; random inputs over `[-20, 20]` reach one once in 8 million,
and none of the checks' had. Now `sincos_core` normalizes its cosine
there, and the math vectors search `tan`'s hardest inputs from 0.004 to
1/128.

## What 0.115.0 does

Nanoseconds a call, as above, and how many times glibc's:

| | 0.114.0 | 0.115.0 | glibc |
|---|---|---|---|
| `tan` | 42.3 (5.6) | 18.6 (2.5) | 7.5 |
| `exp_m1` | 16.8 (2.7) | 6.7 (1.1) | 6.2 |
| `ln_1p` | 19.2 (3.5) | 9.8 (1.8) | 5.5 |
| `pow` | 44.4 (5.7) | 28.8 (3.7) | 7.8 |
| `sinh` | 34.4 (5.3) | 14.8 (2.3) | 6.5 |
| `cosh` | 33.8 (5.2) | 13.3 (2.0) | 6.5 |
| `tanh` | 27.7 (4.0) | 13.8 (2.0) | 7.0 |
| `asin` | 49.8 (13.5) | 21.9 (5.9) | 3.7 |
| `acos` | 50.0 (12.5) | 21.9 (5.5) | 4.0 |
| `atan` | 33.8 (5.0) | 14.3 (2.1) | 6.8 |
| `atan2` | 38.3 (4.0) | 16.3 (1.7) | 9.5 |
| `asinh` | 55.5 (7.3) | 15.8 (2.1) | 7.6 |
| `acosh` | 35.2 (4.6) | 14.5 (1.9) | 7.6 |
| `atanh` | 41.9 (5.7) | 14.7 (2.0) | 7.3 |
| `cbrt` | 25.2 (3.3) | 9.8 (1.3) | 7.7 |
| `hypot` | 10.0 (2.1) | 5.2 (1.1) | 4.8 |
| `sin_pi` | 29.9 (3.4) | 13.2 (1.5) | 8.8 |
| `cos_pi` | 29.4 (3.5) | 12.8 (1.5) | 8.4 |

`pow` is `pow(x, 1.7)` of `x` from 0.001 to 1000, `atan2(x, 1.3)` and
`hypot(x, 1.3)` of `x` from -10 to 10, and the rest as
`bench/float/math.t` says, which now has every function of `f64`. Every
answer is the same as 0.114.0's but `tan`'s where that was wrong. glibc's
`cbrt`, `sinpi` and `cospi` aren't correctly rounded, and their rows
differ from T's in the last bits of the sum.

How often each quick path gives way, of 10 million calls over the
benchmark's range: `tan` once in 711; `sin_pi`, `cos_pi` once in 640;
`ln_1p`, `atanh`, `asinh` and `acosh` once in 1,300 to 1,500; `atan`,
`atan2`, `asin` and `acos` once in 1,430 to 1,530; `cbrt` once in 1,365; `hypot`
never; and `exp_m1`, `sinh`, `cosh` and `tanh` once in 140 to 200, where
they take one `exp` that tests with 2^-61, and almost never below 1,
where `em1_quick` tests with 2^-72.

## How it's checked

As `CLAUDE.md` asks of every change to the math functions, each function
against MPFR (`scripts/math/check.sh`), 10 million inputs a run, at random
bits, over its range and over each branch's (`tan` within 1/128 of 0 and
of π, `exp_m1`, `sinh` and `cosh` from -1.5 to 1.5, `sinh` and `cosh` from
36 to 38 and from 700 up, `cbrt` and `hypot` near the edges of their
quick paths, and so on): 1.66 billion inputs, each both ways, by the
machine's fused multiply-add and by `T_LANG_CFLAGS=-DT_FMA_SOFT`, Dekker's
products and the software `mul_add`; and every input of `tan` of `f32`,
whose double-double path the fix changed. And the greatest error of each
new quick path's value, before its test, over millions of inputs, as MPFR
measures it (`check.sh <fn> f64 error`, of a probe exporting it): each is
within its bound, at most 2^-65.6 (`tan`), and the probe found one
bound that missed a term, `atan_quick`'s, whose series of `uh` lacked
`uh^2 · ul`: up to 2^-66 of `u`, so `asin` reached 2^-65.65 against a
stated 2^-65.8, still well within its test of 2^-64; with the term, 2^-66.7.
The math vectors gain a search
for the hardest inputs of `tan` from 0.004 to 1/128, of `exp_m1`, `sinh`
and `tanh` from -1 to 1, of `sinh` and `cosh` from 1 to 37, and of `ln_1p`
and `atanh` where they take their series; and an input in each interval
of each table each new quick path reads.

## Why it's sound

The quick paths only decide, by lemma M2 of docs/102-math.md: each says a
bound on its error, below the one it tests with, and gives way otherwise.
So each adds no way to be wrong if its bound holds, and the tiers below
it are as they were. The bounds:

- **Q5 (`tan`, `sin_pi`, `cos_pi`).** `sin r` and `cos r` within 2^-65.3
  of each (lemma Q3), normalized, exactly; their quotient within 2^-100,
  as `dd_div_quick`'s `q = nh · (1 / dh)` is within 2^-51.9 of it, so `nh
  - q · dh` is exact (Sterbenz) with its product's error, and the
  correction, times `1 / dh` too, within 2^-51 of itself: within 2^-64.2,
  tested with 2^-63. Of `sin_pi`, `r` is exact and `πr` within 2^-105 of
  itself; lemma Q3's floor of 2^-20 is only of `x`'s reduction, whose
  error is absolute.
- **Q6 (`ln_1p`, `atanh`, `asinh`, `acosh`).** Below 2^-7, `ln_1p` is
  `ln_quick`'s case `c = 1`, `e = 0` of `v = x`, within 2^-66; else `ln u`
  within 2^-66 (lemma Q2), `|ln(1 + x)|` at least 2^-7.1, and `c/u`, at
  most 2^-53, rounded within 2^-106. Below 2^-8, `atanh`'s series leaves
  out 2^-83 and its terms past `a`, below 2^-17.6 of it, are within `4.5 ·
  2^-53`: 2^-68.4; else `w` within 2^-103, and `ln(1 + w)` no more
  sensitive to it. Of `asinh` and `acosh`, `qh + ql = a^2 ± 1` exactly but
  for `ql`'s rounding, the root within 2^-101 (the step's correction is
  within 2^-102, and what it leaves out below 2^-102), `v = a + r` exact
  but for `rl`, and `ln v = ln vh + vl/vh` to 2^-103: within 2^-100, of a
  result at least 2^-26.5, so 2^-73.5, besides `ln_quick`'s 2^-66. Tested
  with 2^-64.
- **Q7 (`exp_m1`, `sinh`, `cosh`, `tanh`, `pow`).** `em1_quick`'s `r` is
  within 2^-90.5, `EXP_C1 + EXP_C2`'s error times `k`, and `e^r - 1`
  within 2^-80 of itself; `2^m · th - 1` and `th · ph` are exact, so of `k
  = 0` it's within 2^-80, and else `|x|` is at least 2^-13.6, `e^x / |e^x -
  1|` at most 2^13.6, and the errors within 2^-88.9 of `e^x`: 2^-75.3,
  tested with 2^-72. `exp_quick`'s value is within 2^-63.3 of `2^m`
  (lemma Q1), at most `e^x`, and its low part rounded within 2^-65.5 when
  it's added to: within 2^-63 of `e^x`. So from 1 on `e^x - 1` is within
  2^-62.4 (as `e / (e - 1) < 1.59`), `tanh`'s `(A - 1)/(A + 1)` within
  2^-61.9 (of `A` at least `e^2`), `sinh` within 2^-62.3 (`coth 1 <
  1.32`) and `cosh` within 2^-62.7; tested with 2^-61. From 37 on, they
  leave out `e^-a`, below 2^-106 of `e^a`. `pow`'s `y ln x` is within
  2^-80.5 of itself (`ln_core`, lemma M1; 2^-81 until retrospective 22
  measured it), so 2^-71 below 708, which `e^` makes 2^-70 of a value
  from 1 to 2, and `exp_quick2` rounds `r` once at its scale, as
  `exp_quick` does: within 2^-63.25, tested with 1.5 · 2^-63. Where `x^y`
  is a float, its quick path decides that float; where it's halfway
  between two, it can't decide; so `pow_exact` (lemma M4) need only come
  after it.
- **Q8 (`atan`, `atan2`, `asin`, `acos`).** `c` has 7 bits, so `c · dh`
  and `c · nh` are exact as two `f64`s, and `nh - c · dh` as a two-sum;
  `n - c d` within 2^-103 of `d`, `d + c n` within 2^-104 of itself, so `u`
  within 2^-102 of itself and 2^-103 besides, and at most 2^-7 and a
  little; `atan u - u` of `uh`, at most 2^-15.6 of `u`, within `4.5 ·
  2^-53` of itself and leaving out 2^-73.5; `uh^2 · ul`, what that lacks
  of `atan u - u` of `u`, as `ul` may be 2^-52 of `u`; and the low part's
  roundings: within 2^-65.8 of `u`, which is at most the result. Of `asin` and
  `acos`, `1 - a^2` within 2^-104 and its root within 2^-101, to which
  `atan(a / s)` is no more sensitive. Tested with 2^-64.
- **Q9 (`cbrt`).** `v` exact, as `ln_quick`'s; `v/3` exact as `v · (1/3)`'s
  high part, an exact product, with the rest; `v^2 R(v)`, below 2^-17.1,
  within `5.5 · 2^-53` of itself, and leaving out 2^-69.2; the low parts'
  sums rounded within 2^-68.6; `cbrt(1/c) · 2^(r/3)` within 2^-104; and
  the product with it exact but for 2^-68: within 2^-66 of `cbrt a / 2^k`,
  tested with 2^-64. Scaling by `2^k` is exact, as a cube root is never
  subnormal.
- **Q10 (`hypot`).** Of `a` from 2^-450 to 2^500 and `b` from 2^-27 of it,
  the squares and their errors are normal, so exact; their sum within
  2^-105; its root, as in Q6, within 2^-101; tested with 2^-98. A value
  halfway between two floats, as `hypot` has, can't be decided, and goes
  the old way, whose comparison is exact (lemma R1 of
  docs/103-more-math.md).
- **B1 (`tan`'s fix).** `dd_div` divides what's left over by `bh`, so
  it's within 2^-100 of the quotient where `bl` is within a few of `bh`'s
  last bits: of each of `sincos_core`'s values but its cosine where `j =
  0`, which it now normalizes, by a two-sum of a greater and a lesser,
  exactly, so no value changes and no answer but `tan`'s.

## What it doesn't do

- **As fast as the C library's.** The `f64` functions are 1.1 to 5.9
  times glibc's, which isn't correctly rounded and stops sooner.
- **`asin` and `acos` without a square root and a division in a row.**
  Taylor polynomials around points of a table, as CORE-MATH's, would
  need neither; they're about five times glibc's.
- **A quicker `ln` for `pow`.** `pow` takes `ln_core`, the double-double
  `ln`, as `y ln x` must be within 2^-71.5; a `ln` within 2^-76 by a
  bigger table would be quicker.
- **The `f32` functions** are as step 106 left them, all quick.

## Decisions

- **D1 (Claude's): quick paths as step 106's (its D3)**, before the
  double-double paths, which stay as they were checked.
- **D2 (Claude's): one `exp` where it cancels little.** From 1 on,
  `exp_m1`, `sinh` and `tanh` take `exp_quick`'s value rather than the
  double-double `e^x - 1`, and `cosh` everywhere: in the benchmark
  `exp_m1` 10.2 ns to 6.7, `cosh` 20.1 to 13.3, `tanh` 17.5 to 13.8, for a
  test of 2^-61, which gives way about once in 180 calls; below 1, where it
  cancels more, `em1_quick`.
- **D3 (Claude's): `pow_exact` after `pow`'s quick path**, as `pow`
  of `f32` already had it: a quick path that decides is right of an exact
  value too.

## Exercises

1. `tan_quick` normalizes `sincos_quick2`'s values before it divides.
   What does a quotient of `h + l` by `dh + dl` come to, if `dl` is 2^-15
   of `dh` and only `dh` divides what's left over?
2. Why must `em1_quick`'s `r` be a double-double, where `exp_quick`'s
   needn't be?
3. `atan_quick` never works out `n / d` in double-double. Why doesn't it
   need to?
4. Below 1, `sinh` is `(M(a) - M(-a)) / 2`, not `(e^a - e^-a) / 2`. What
   would the second's error be at `a = 2^-10`?

## Reading

- Jean-Michel Muller et al., *Handbook of Floating-Point Arithmetic*
  (Birkhäuser, 2018), chapters 4 and 10: double-double arithmetic and
  evaluating the elementary functions.
- Abraham Ziv, *Fast evaluation of elementary mathematical functions
  with correctly rounded last bit* (ACM TOMS, 1991): the tiers, each
  tried only when the one before can't tell.
- Alexei Sibidanov, Paul Zimmermann and Stéphane Glondu, *The CORE-MATH
  project* (ARITH 2022), whose `cbrt`, `asin` and `pow` take tables of
  polynomials.
