# Step 113: plain data, lent to C

Code: `Plain` and `size_of` in `core/mem.t`, `byte_len` in
`core/slice.t`; `PLAIN`'s rules in `builtin_arm` and `refuted`
(`src/traits.rs`); `Checker::extern_generics`, `c_value` and `crosses`
in `src/check/externs.rs`; `consumer` in `src/check/refine/targs.rs`;
`Interp::plain_size`, `Interp::value_size` and `byte_len`'s measure in
`src/interp.rs`; `SizeOf` and `ByteLen` in `Gen::intrinsic_body`, and
`c_name`, in `src/cgen.rs`; `Executable::intrinsic_targs` in
`src/mono.rs`.

Step 112 lent C references for a call, of C's own types: an `&mut i32`,
a `&[f32]`, an import for each. CUDA's `cuMemcpyDtoH` copies the GPU's
bytes into any buffer of the host's, as C's `memcpy` does, and a library
that wraps it, a GPU's buffer of `f32`s, or of `[f32; 4]`s, or of `u8`s,
is generic in what the buffer holds: it can't name the one type an import
takes. This step lets it:

- **`core::mem::Plain`**: the types whose values are their bytes, every
  pattern of them one. The integers, the floats, and arrays of them.
- **Imports generic in `Plain` types**, whose values C is lent behind a
  reference, as C's `void *`.
- **`core::mem::size_of::<T>()`**, and a slice's **`byte_len()`**: how
  many bytes C is lent of it.

```rust
use core::mem::Plain;

extern fn cuMemcpyDtoH_v2<T: Plain>(
    dst: &mut [T],
    src: u64,
    bytes: { n: usize | n <= dst.byte_len() },
) -> i32;

/// Copies what's at the GPU's address `at` into `dst`, as many bytes as
/// it takes: `f32`s, `u8`s or `[f32; 4]`s.
fn download<T: Plain>(dst: &mut [T], at: u64) -> i32 {
    let n = dst.byte_len();
    // SAFETY: `cuMemcpyDtoH` writes `n` bytes, `dst`'s, and reads as many
    // of the GPU's at `at`, where there are that many.
    unsafe { cuMemcpyDtoH_v2(dst, at, n) }
}
```

## Plain data

A type is `Plain` when C may write any bytes at all in one of its values,
as many as it takes, and leave a value of it:

| `Plain` | |
|---|---|
| `i8` to `i64`, `u8` to `u64`, `isize`, `usize` | every pattern of an integer's bytes is one of its values |
| `f32`, `f64` | and of a float's: a NaN is one |
| `[T; N]`, of a `Plain` `T` | its values one after another, with nothing between |

| Not `Plain` | |
|---|---|
| `bool` | two of a byte's 256 patterns are `bool`s: C could write a 2 |
| `char` | most `u32`s aren't a Unicode scalar value |
| references, boxes, `Ptr`s | an address C could make up |
| structs, enums, tuples, `()` | T promises nothing of how they're laid out (docs/33-c-backend.md) |

It's `Copy`, and sealed, as `Int` is: the checker says which types have
it, and nothing else can:

```rust,error
use core::mem::Plain;

#[derive(Copy, Discard)]
struct Point { x: f32, y: f32 }

impl Plain for Point {}
// error: `core::mem::Plain` is built in: only the integer and float types, and arrays of them, implement it

fn main() {}
```

A struct of `f32`s, laid out as C would, with nothing between its
fields, could be `Plain`: that's a promise of a layout, `#[repr(C)]`,
which T doesn't make yet.

## Lending plain memory

An import may have type parameters, each `Plain`, and C is lent values of
them only behind a reference, `&T`, `&mut T`, `&[T]`, `&mut [T]`, in
arrays, or in a `Ptr<T>`: what C gets is an address, a `void *`, the
same at every type. So every copy of the import is a call of the one C
function. A value of one by itself crosses as C's `float` or `uint32_t`
would, in different registers, which no one C function takes both of:

```rust,error
use core::mem::Plain;

extern fn put<T: Plain>(x: T) -> i32;
// error: an imported `extern fn` takes its type parameters' values only behind a reference, where C sees a `void *` at every type, not `T`

fn main() {}
```

And a type parameter with no bound could be a `bool`, or a reference:

```rust,error
extern fn put<T>(src: &[T], n: usize) -> i32;
// error: a type parameter of an imported `extern fn` must be `Plain`

fn main() {}
```

An import has no lifetime, effect, `unsized` or const parameters, and an
export has no generic parameters at all: C calls it as it is.

## Sizes

`size_of::<T>()` is how many bytes a value of `T` takes, as C lays it
out, and `s.byte_len()` how many `s`'s values do. It's a measure, as
`len()` is, so an import can say how much of what it's lent C may read or
write, and its callers prove they keep to it. The checker knows nothing
more of it: not that it's `len()` times `size_of::<T>()`. So the way to
pass it is to pass it, or what's proved to be no more:

```rust
use core::mem::{Plain, size_of};

/// `n`, which is at most how many bytes `s` takes.
fn bytes_of<T: Plain>(s: &[T], n: { n: usize | n <= s.byte_len() }) -> usize { n }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&size_of::<f64>())?;           // expect: 8
    out.line(&size_of::<[[u16; 3]; 2]>())?; // expect: 12
    let xs = [1.5f32, -2.0, 0.25];
    let s = xs.as_slice();
    out.line(&bytes_of(s, s.byte_len()))?; // expect: 12
    if s.byte_len() >= 4 {
        out.line(&bytes_of(s, 4))?; // expect: 4
    }
    Ok(())
}
```

## What C makes

Code generic in a `T` with no bound can't make a `T`: whatever it gives
back, or leaves behind a `&mut`, is a `T` it was given (step 55's free
theorems, docs/60's refined type arguments). Code generic in a `T:
Plain` can, by having C write one. So a `Plain` bound counts as one that
makes values, as an `Int` bound does: what such a function gives back
needn't be one of its arguments,

```rust,error
use core::mem::{Plain, size_of};

extern fn set<T: Plain>(dst: &mut T, b: u8, n: usize);

fn pick<T: Plain>(a: T, b: T) -> T {
    let _ = b;
    let mut x = a;
    // SAFETY: `set` writes the `n` bytes of the `T` it's lent.
    unsafe { set(&mut x, 0xff, size_of::<T>()) };
    x
}

fn main() {
    let r: usize = pick(1, 2);
    let b = [0u8; 4];
    let _ = b[r];
    // error: can't prove `i < self.len()` for argument `i` of `index`
}
```

and a refined value can't be lent to it, whose refinement C wouldn't
keep:

```rust,error
use core::mem::Plain;

extern fn fill<T: Plain>(dst: &mut [T], b: u8, n: { n: usize | n <= dst.byte_len() });

fn main() {
    let mut a: [{ v: usize | v < 4 }; 2] = [0, 1];
    let s = a.as_mut_slice();
    let n = s.byte_len();
    // SAFETY: `fill` writes the `n` bytes it's told, of what it's lent.
    unsafe { fill(s, 0xff, n) };
    // error: can't prove `v < 4` of what `fill` may write behind argument `dst`: `T: core::mem::Plain` can make or change a value of it
}
```

## A GPU

t-libs' `cuda` package wraps CUDA's driver API with these: a `Buffer<T>`
of the GPU's memory, for any `Plain` `T`, copied to and from with
`cuMemcpyHtoD` and `cuMemcpyDtoH`, each imported once, generic. What
the GPU's memory holds reaches a program only through `copy_to`, into
`Plain` values; and `launch` asks CUDA how many parameters the kernel
takes, and how big each is (`cuFuncGetParamInfo`), and refuses arguments
that aren't those, so CUDA reads nothing of the host's but them.

Loading a kernel of PTX's is `unsafe` (`Module::load_ptx`): its code can
write anywhere the GPU reaches, and a GPU reaches the host's memory where
the driver lets it, as NVIDIA's does on Linux with HMM. This step said it
was safe, that a kernel reads and writes only the GPU's memory, and
retrospective 24 wrote a refined value of the program's with one, on this
machine. A kernel in T is safe to launch (docs/114-kernels.md, lemma K6).

Its tests, on an RTX 5070, add vectors; refuse launches with too few
arguments, or a `u64` where the kernel takes a `u32`; and multiply
matrices with 40 lines of PTX that add in `matrix::mul`'s order, `k` from
0 up, each product and each sum rounded on its own (`mul.rn` and
`add.rn`, which no compiler fuses): the products are `matrix::mul`'s to
the bit at five shapes, from 1 by 1 by 1 to 200 by 300 by 70, and aren't
with a fused multiply-add in their place.

## Why it's sound

> Every pattern of a `Plain` type's bytes is a value of it, and C is lent
> memory of one only behind a reference of its type, for the call: so
> what C writes there is a value of the type, in a place of the type, as
> T's own writes are.

- **P1 (plain data).** An integer's bytes are its bits, every pattern a
  value; so are a float's, a NaN being one (docs/101-floats.md); an
  array's values are contiguous (C11 §6.2.5), with nothing between, so
  its bytes are its values'. No other type is `Plain` (`builtin_arm`),
  nor can be made one: the trait is sealed, its impls the checker's.
  So C writing any bytes in a `Plain` value leaves a value of its type.
- **P2 (C makes values).** Code generic in `T: Plain` can have C make a
  `T`, so the bound isn't a *consumer* (`consumer`, lemma A5 of
  docs/60) nor a marker (docs/83): a call of such code is walked as
  one that may leave any `T` where it's lent one (A2 of docs/60), and
  no free theorem (docs/55) is drawn of what it gives back. Which is
  why `Plain` is in `consumer`'s list beside `Int`, whose literals make
  values: neither has a method that does.
- **G1 (generic imports).** C is lent a `Plain` type parameter's values
  only behind a reference, so it gets an address, a `void *`, at every
  type, and each copy of the import calls the one C function, through a
  name of its own (F4 of docs/112-ffi.md). The call's obligation is
  F1's: C reads and writes only within what it's lent, which `byte_len`
  lets its refinements say, and keeps nothing once it returns. What it
  writes is a value of `T` (P1), in places of type `T`: so lemma L1′ of
  docs/109-what-a-lend-keeps.md, that what's written through a `&'a mut
  W` is values of `W` in places of type `W`, still holds, and every frame
  the checker draws from it. A byte view, a `&mut [u8]` of a slice of
  `f32`s, wouldn't keep it: a postcondition framed by the `u8`s its
  result writes could name an `f32` field the view writes, and the
  checker would go on believing it. That's why there's none.
- **S (sizes).** `size_of` is how many bytes a value's integers and
  floats take: an integer's or a float's C size, and an array's length
  times its values', which lie one after another in its struct's C array,
  with nothing between. That's C's `sizeof` of the type, but for an array
  of none, whose struct C gives a byte that holds no value: `size_of`
  says 0 of it, and of arrays of it, so C is lent none of that byte. The
  interpreter's is the same, a `usize` being
  8 bytes in both. `byte_len` is `len()` times it, in both. As a measure
  it's of the reference, as `len()` is, so nothing written through a
  `&mut` changes it. No type takes more bytes than a 32-bit machine's
  greatest `isize` (lemma A7 of docs/22-arrays.md), so neither is ever
  more than a `usize` holds.

## Testing it

The rules are in `tests/t`: `err_extern_import_*` and
`extern_import_generic.t` for imports, `*plain*` for the trait, with an
`err_soundness_plain_*` for each way around it: a refined slice, array or
field lent to C, directly or through generic code; a value C made given
back where a free theorem would say it was given; an iterator's item C
made, given to a closure walked knowing what the iterator gives.
`tests/extern/hosted_plain.t` lends C, with the C file beside it, `f32`s,
`u32`s, `[f32; 2]`s and a `u64` through one generic import each way, and
checks `size_of` against C's `sizeof`. The families of
`tests/generated/lent_whole.rs` and `generated_free_theorem_forms` have
a `Plain` bound among their ways to make a value. Each rule's check was
taken out, one at a time, and a test failed each time.

## Decisions

- **D1 (owner's): imports generic in `Plain` types,** rather than a byte
  view, `as_bytes_mut() -> &mut [u8]`, which breaks lemma L1′, and which
  the interpreter, whose values have types, not bytes, couldn't run; or
  an import for each type, under a `#[link_name]`, which a library of
  buffers would need twenty of, and a buffer of a program's structs
  couldn't have.
- **D2 (owner's): the name `Plain`,** plain data, rather than `Pod`.
- **D3 (Claude's): the integers, the floats and arrays of them,** sealed,
  and `Copy`. `bool` could be lent for C to read, never to write: a
  second trait, as zerocopy's `IntoBytes` is beside `FromBytes`, once
  something needs it.
- **D4 (Claude's): `byte_len` is a measure the checker knows nothing
  more of,** rather than `len()` times `size_of::<T>()`, a product of two
  unknowns where `T` is generic: passing it is all the CUDA library needs.
- **D5 (Claude's): an import's type parameters only,** no lifetime,
  effect, `unsized` or const parameter, which nothing needs.

## Deliberately missing (coming later)

| Missing | Why it's missing |
|---|---|
| `#[repr(C)]` structs as `Plain` | a promise of a layout, and of no padding: graphics' vertices need it |
| `bool` lent for C to read | a second trait, for what may be read as bytes but not written |
| a byte view, `as_bytes()` | lemma L1′, and the interpreter's typed values |
| that `byte_len()` is `len()` times `size_of::<T>()` | a product with a type's constant; not needed yet |
| const parameters of an import | `&[u8; N]` for any `N`: nothing needs it |

## Exercises

1. Why can't an import take a `T: Plain` by value? Write the C
   declarations two copies of one would need.
2. Make `bool` `Plain`, and write the program C breaks: a `match` on a
   `bool` that's 2.
3. Write `as_bytes_mut(&mut [f32]) -> &mut [u8]`, and a function whose
   `ensures` lemma L2′ of docs/109 frames, which a write through it
   breaks.
4. `Plain` has no methods. Why isn't it a consumer, as `Ord` is?

## Reading

- The `bytemuck` crate's `Pod`, and `zerocopy`'s `FromBytes` and
  `IntoBytes`; Rust's safe transmute project, `TransmuteFrom`.
- ISO/IEC 9899:2011 (C11), §6.2.5 and §6.2.6: types and their
  representations.
- P. Wadler, *Theorems for free!* (FPCA 1989): what a bound that makes
  values takes away.
- NVIDIA, *CUDA Driver API*, *Memory Management* and *Execution
  Control* (`cuFuncGetParamInfo`); *PTX ISA*, on `.rn` and contraction.
