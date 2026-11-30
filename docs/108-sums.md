# Step 108: sums in lanes

Code: `core/float/sum.t` (`block_sum`, `block_dot`, `join`, `split`, and
`sum` and `dot`, which cut a long slice in two), `Float::sum` and
`Float::dot` (`core/num.t`, each type's in `core/float.t`), `[F]::sum` and
`[F]::dot` (`core/slice.t`), and the `lanes` run of `bench/float/dot`.

A sum in order is a chain: each add waits for the one before, three or
four cycles, while the machine could start two a cycle. No compiler may
break the chain, as adding in another order gives another answer, so a
dot product in order is as slow in C and Rust as in T (step 105), unless
the program is built with fast-math, which lets the compiler choose an
order, a different one on each machine and at each optimisation level.
T's sums choose one order, the same everywhere, that a machine adds side
by side: `a.sum()` and `a.dot(b)` of a slice of floats.

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let a: [f64; 4] = [1e16, 1.0, -1e16, 1.0];
    // In order, the first 1.0 is lost against 1e16; in lanes, each value
    // has a lane of its own, and the big ones cancel first.
    out.line(&f"{a.as_slice().sum()} {((a[0] + a[1]) + a[2]) + a[3]}")?; // expect: 2.0 1.0
    let b: [f64; 4] = [0.5, 2.0, 0.5, 2.0];
    out.line(&a.as_slice().dot(b.as_slice()))?; // expect: 4.0
    let none: [f32; 0] = [];
    out.line(&none.as_slice().sum())?; // expect: -0.0
    Ok(())
}
```

## The order

The values go to *lanes*, 64 bytes of them, a cache line, as wide as an
AVX-512 register, two AVX ones or four of SSE's and NEON's: `L` is 8 of
an `f64`, and 16 of an `f32`. A *block* is 128 values a lane, 1,024 of an
`f64`, 2,048 of an `f32`.

- **A block or less.** Lane `k` starts from `-0.0` and adds, in order, the
  values at `k`, `k + L`, `k + 2L` and so on. Then the lanes are joined as
  a vector register's are: the second half is added to the first, lane by
  lane, then the second half of that to its first, to one lane, whose sum
  is the block's. Of 8 lanes, `((l0 + l4) + (l2 + l6)) + ((l1 + l5) + (l3
  + l7))`.
- **More than a block.** The slice is cut after `m`, the greatest block
  times a power of two that's less than its length, and the sums of the
  two parts are added, the first plus the second.

```text
n = 3 blocks and a bit:   (B0 + B1) + (B2 + rest)
n = 5 blocks:             ((B0 + B1) + (B2 + B3)) + B4
```

`dot` is the same, of the products `a[i] * b[i]`, each rounded: two
roundings a value, as `a * b + c` has. A fused multiply-add would give
one, but it's not an instruction of every x86-64 machine, and one worked
out in software can't be vectorised.

So an empty slice's sum is `-0.0`, as Rust's `iter().sum()` is: it's the
one value that adding changes nothing of, `-0.0 + 0.0` being `0.0`. A
lane with nothing in it changes nothing, so one value's sum is that value,
`-0.0` too, and the sum of a short slice depends only on its values.

## Why this order

- **Lanes**, so that the machine adds side by side, without fast-math: as
  each lane is a chain of its own, a compiler that keeps every operation
  as written may still put eight of them in vector registers, and the
  vectorisers of clang and gcc do. In T, `block_sum` cuts a row of `L`
  values off the front of the slice at a time, so the loop over a row
  checks no index, in a debug build either, and the C compiler sees a
  whole row.
- **64 bytes**, rather than eight lanes of each: an `f32`'s dot product
  takes 0.050 seconds in 16 lanes against 0.070 in 8 below, as SSE's
  four `f32`s a register make 8 lanes only two chains; with AVX, one.
- **Blocks, joined pairwise.** In lanes alone, each lane is a chain an
  eighth or a sixteenth as long as the slice, and the error grows with
  it. Here a value goes through at most 128 adds of its lane, 3 or 4 to
  join the lanes, and one for each halving of the slice, about 150 for a
  billion values. Sums of `0.1f32`, whose exact values are 100,000.0015,
  1,000,000.015 and 10,000,000.15:

  | | in order | lanes only | T's `sum` |
  |---|---|---|---|
  | a million | 100,958.34 | 100,060.0 | 100,000.09 |
  | ten million | 1,087,937.0 | 1,005,958.56 | 1,000,001.0 |
  | a hundred million | 2,097,152.0 | 9,906,993.0 | 10,000,010.0 |

  Joining blocks of 1,024 `f64`s costs 1 to 3% against lanes alone; of
  128, 17 to 25%. NumPy and Julia sum pairwise for the same reason.
- **Cut at a power of two.** Whole blocks are joined in a perfect binary
  tree, and the last parts, smaller each time, to the right: the order a
  binary counter of blocks keeps, so a sum can be taken as the values
  come, with a stack of partial sums, its length unknown. And each part
  is a sum of its own: threads, or a GPU, may take one each and give the
  same bits.

## What 0.116.0 does

Seconds, of a dot product of 4,096 `f64`s 200,000 times
(`bench/float/run.py dot`), on an AMD Ryzen 9 7950X, and how many times
Rust's; `dot lanes` is `a.dot(b)` in T, and in Rust and C the same order
written out, the same to the bit:

| | T | T, `--release` | T, gcc | Rust | C, clang | C, gcc |
|---|---|---|---|---|---|---|
| `dot` | 0.549 (1.00) | 0.548 (1.00) | 0.550 (1.00) | 0.549 | 0.549 (1.00) | 0.548 (1.00) |
| `dot lanes` | 0.105 (1.00) | 0.104 (0.99) | 0.106 (1.01) | 0.105 | 0.105 (1.00) | 0.106 (1.01) |

Five times as fast, and as fast as C's vector types give on x86-64's
baseline, SSE2, which `t build` compiles for. Of 1,024 values, which
the L1 cache holds, 0.097 seconds against 0.53, in debug and release
builds alike, with clang or gcc. Built for a machine with AVX2
(`T_LANG_CFLAGS=-mavx2`), 0.068, the same bits.

The sums are T, the same code in the interpreter, which is about as slow
there as any other loop.

A matrix multiply needs none of this. In the order `i, k, j`, as
`bench/float/matmul.t`'s tiles are, its innermost loop is `c[j] = c[j] +
a * b[j]`: each element's sum is in order, the elements are independent,
and it vectorises as written.

## How it's checked

A generated family, `sums` (`tests/generated/sums.rs`), writes the
definition again in Rust, a value at a time, and checks T against it,
both types, in the interpreter, a debug build and a release one: slices
each side of a row, a block, and two, three and four blocks, and at
random up to five, of values of six kinds, chosen so that their sum
depends on the order (the family checks that most differ from a sum in
order, and some past a block from lanes without blocks): of either sign
across 2^50, positive, any finite value, any bits, zeros of both signs
and the least subnormals, and big ones that cancel among small ones. It
also sums a slice one or two values in, in case a machine's loads
aligned differently changed what's added to what, and checks that `dot`
by ones is `sum`. Twelve mutations, each breaking a rule above (a lane
from `0.0`, the lanes joined in another order, the tail all in one lane,
blocks a doubling too small, cuts a block apart rather than doubling, 8
lanes of an `f32`), each failed it.

The benchmark checks the order once more, in other languages: `dot
lanes` of values whose sum in order differs from in lanes, written again
in Rust and C, gives the same bits as T's.

## Why it's sound

- **S1 (the same everywhere).** `sum` and `dot` are T over `+`, `*` and
  slices, so what each gives is what IEEE 754 says of the operations
  they do, in the order they do them (F2 and F7 of docs/101-floats.md),
  in the interpreter and in every build: the C compiler is given
  `-ffp-contract=off` and nothing that lets it reorder, so to vectorise
  it may only do side by side what is already independent. A release
  build leaves out only checks the checker proved (R1 of
  docs/105-float-speed.md), and `block_sum` proves its indices.
- **S2 (it's the order said).** `split` gives an `m` with `b <= m < n`
  and `n - m <= m`, as its refinement says and the checker proves; so each
  part is shorter, the recursion ends, and the first part is a block
  times a power of two, whose own cuts fall at halves. `join` of a power
  of two `L` adds each lane once: at each width `w`, lanes `w` to `2w - 1`
  into `0` to `w - 1`. The family is the check that the T says what the
  definition does.
- **S3 (a counter).** Cutting at the greatest `m` of the form `B · 2^j`
  below `n` is what a binary counter of blocks builds: the first `2^j`
  blocks are its highest digit's perfect tree, and the rest, at most
  half of `n`, is cut the same way, so the parts are the counter's
  digits from the highest, each added to the sum of those after it.

## What it doesn't do

- **Sums of what isn't a slice**: of an iterator, or of a function's
  values, `Σ (x_i - m)^2` without a slice of the terms. A program can
  write the order out, as `bench/float/dot.rs` does, but needs a slice to
  call `sum`.
- **Other reductions**: the least or greatest value, which every order
  gives alike, `maximum` being associative, though a C compiler won't
  vectorise it without being told NaNs can't occur.
- **Wider vectors by default.** `t build` compiles for x86-64's baseline,
  as Rust does; built for AVX2, a dot product takes 30% less time here,
  and the program runs only on machines that have it.
- **Threads**: the order allows them, a part each, but `sum` takes one.

## Decisions

- **D1 (owner's): lanes in blocks, the blocks joined pairwise**, rather
  than eight lanes over the whole slice: as fast, within 3%, and accurate
  as NumPy's, and the same bits whichever part a thread takes.
- **D2 (owner's): 64 bytes of lanes**, 8 of an `f64` and 16 of an `f32`,
  rather than 8 of each: an `f32`'s sums 1.4 times as fast on SSE, about
  twice with AVX.
- **D3 (owner's): from `-0.0`**, the identity of `+`, rather than `0.0`:
  one value's sum is that value.
- **D4 (owner's): `a.sum()` and `a.dot(b)`** on slices of any `F: Float`,
  calling `F::sum` and `F::dot`, each type's lanes; rather than `F::sum`
  alone, or the slice methods and `Float::lanes()`.
- **D5 (Claude's): in T**, rather than an intrinsic in the C shim and the
  interpreter: nothing more trusted, one definition, and the compilers
  vectorise it as well as C's vector types.
- **D6 (Claude's): each product rounded**, rather than by `mul_add`, which
  x86-64's baseline lacks, and which, worked out in software, nothing
  vectorises.

## Exercises

1. Sum `[1e16, 1.0, -1e16, 1.0]` in lanes by hand. Which order of the
   same four values would give 0?
2. Why is `-0.0` the identity of `+`, and not `0.0`? What does `[0.0,
   -0.0].sum()` give?
3. A slice of 2,049 `f64`s: where is it cut, and how deep is the deepest
   value's chain of adds?
4. Write `Σ (x_i - m)^2` of a slice in `sum`'s order, without a second
   slice. Where would a stack of partial sums be needed?
5. Two threads each sum half of a slice of 3,000 `f64`s and add the
   results. Do they get `sum`'s bits? Where must they cut?

## Reading

- Nicholas J. Higham, *The accuracy of floating point summation* (SIAM
  Journal on Scientific Computing, 1993), and *Accuracy and Stability of
  Numerical Algorithms* (2002), chapter 4: pairwise summation's bound.
- Pierre Blanchard, Nicholas J. Higham and Theo Mary, *A class of fast and
  accurate summation algorithms* (SIAM Journal on Scientific Computing,
  2020): blocks.
- James Demmel and Hong Diep Nguyen, *Parallel reproducible summation*
  (IEEE Transactions on Computers, 2015): the same bits in any order, at
  a price.
- NumPy's `pairwise_sum` (`numpy/_core/src/umath/loops_utils.h.src`):
  blocks of 128, eight accumulators.
