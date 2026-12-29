# Step 22: arrays

Code: `core/array.t` (`[T; N]`'s methods, mostly safe code over three
intrinsics, and `from_fn`), `src/types.rs` (`Type::Array`, `Type::Nat`,
`Params`' const parameters), `src/check/generics.rs` (`len`, the kinds of
type arguments), `src/check/expr.rs` (T-Array, T-Repeat),
`src/check/patterns.rs` (array patterns), `src/check/refine.rs`
(`Val::Array`, `Walk::length`, `PredName::Const`), `src/mono.rs` (a const
parameter as a value) and `src/interp.rs` (an array's `Slots`).

Until now, a run of values one after another had to be on the heap, in a
`List`, or somewhere else seen through a slice. An *array*, `[T; N]`, is
exactly `N` values of type `T`, inline: in a local, a field, or another
array, with no allocation and no pointer to follow.

```rust
fn total(s: &[i64]) -> i64 {
    let mut sum: i64 = 0;
    for x in s.iter() {
        sum = core::num::wrapping_add(sum, *x);
    }
    sum
}

#[derive(Copy, Discard)]
struct Rgb { c: [u8; 3] }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut a = [1, 2, 3, 4];
    a[0] = 10;
    out.line(&a[0])?;                // expect: 10
    out.line(&a.len())?;             // expect: 4
    out.line(&total(a.as_slice()))?; // expect: 19
    let z: [i64; 3] = [7; 3];
    out.line(&total(z.as_slice()))?; // expect: 21
    let p = Rgb { c: [255, 128, 0] };
    out.line(&p.c[1])?; // expect: 128
    Result::Ok(())
}
```

`[1, 2, 3, 4]` lists its values, so its type is `[i64; 4]`; `[7; 3]` is
three copies of `7`. `a[0]` is `*a.index(0)`, as for a slice, proved in
range from `0 < 4` (docs/21-measures.md), so nothing here can panic, and
an array isn't a slice: `as_slice()` makes one.

## The length is in the type

An array's length is part of its type: `[i64; 3]` and `[i64; 2]` are as
different as `i64` and `bool`, so a value of one can't be used as the
other.

```rust,error
fn main() {
    let _a: [i64; 3] = [1, 2];
}
// error: expected `[i64; 3]`, found `[i64; 2]`
```

That's what makes `len()` known everywhere: it's `N`, for every value of
the type, wherever it's asked, unlike a slice's, which is the reference's
and only known as the program runs.

> **Lemma A1.** Every value of `[T; N]` has exactly `N` values in it.

A literal of `k` values has type `[T; k]`; `[v; n]` has `n`; `from_fn`
makes as many as its result's type says. Nothing changes how many there
are: there's no `push`, and `index_mut` writes over one. The interpreter
checks it, as an array's values are kept as exactly that many slots.

## Const parameters

A function that takes an array of any length is generic over it, with a
*const parameter*: `const N: usize` stands for a length the caller picks,
as a type parameter stands for a type. It's worked out from the
arguments, or written, and in the body it's a `usize`, the same all
through the call.

```rust
fn sum<const N: usize>(a: &[i64; N]) -> i64 {
    let mut s: i64 = 0;
    let mut i: usize = 0;
    while i < N {
        s = core::num::wrapping_add(s, a[i]);
        i = i + 1;
    }
    s
}

fn zeros<const N: usize>() -> [i64; N] { [0; N] }

/// The last `N` values pushed.
#[derive(Discard)]
struct Ring<T, const N: usize> { buf: [T; N], head: { h: usize | h < N } }

impl<T: Copy, const N: usize> Ring<T, N> {
    fn push(&mut self, v: T) {
        self.buf[self.head] = v;
        let next = self.head + 1;
        self.head = if next < N { next } else { 0 };
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&sum(&[1, 2, 3]))?;    // expect: 6
    out.line(&sum(&[5; 10]))?;      // expect: 50
    out.line(&zeros::<3>().len())?; // expect: 3
    let mut r: Ring<i64, 2> = Ring { buf: [0, 0], head: 0 };
    r.push(1);
    r.push(2);
    r.push(3);
    out.line(&r.buf[0])?; // expect: 3
    Result::Ok(())
}
```

`Ring`'s `head` is always an index of `buf`: its refinement names `N`,
which is how long `buf` is, so `self.buf[self.head]` is proved in range,
and `push` keeps the invariant, as `next < N` says.

A const parameter is a parameter of a kind of its own, as an effect
parameter is (docs/17-retrospective-1.md): the declaration says which, and
using one as the other is an error, never a matter of spelling.

```rust,error
fn f<T>(a: [i64; T]) {}
// error: `T` is a type parameter, not a const; declare it as `const T: usize`
```

```rust,error
fn zeros<const N: usize>() -> [i64; N] { [0; N] }

fn main() {
    let _z = zeros::<i64>();
}
// error: this argument of `zeros` is a length, not a type
```

Its name is upper case, `N` or `CAP`: it's a constant, as a global will
be, and the `non_upper_case_globals` lint says so.

> **Lemma A2.** Two lengths are equal only if they're the same `Nat`, or
> the same const parameter, or one is a variable that becomes the other.

There's no arithmetic on lengths, no `[T; N + 1]`, so equality is
syntactic, and unification stays the first-order unification it was
(docs/03-inference.md): decidable, with most general solutions.
Monomorphisation replaces each const parameter by the `Nat` it is in the
copy, and polymorphic recursion can't grow a length, as a type argument
for one is only ever a literal or a parameter.

## Making arrays

`[a, b, c]` is an array of what it lists, all of one type. `[v; n]` is
`n` copies of `v`, so `v` must be `Copy`; and `n` must be known before the
program runs, as it's the array's length: an integer literal or a const
parameter.

```rust,error
fn main() {
    let n: usize = 3;
    let _a = [0; n];
}
// error: an array's length must be an integer literal, a const parameter or a const
```

An array of values that aren't `Copy`, a list in each place say, is made
by `core::array::from_fn`, which calls its closure with each index in
turn, and does what that does:

```rust
use alloc::list::List;

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    let squares: [u64; 4] = core::array::from_fn(|i| i as u64 * i as u64);
    out.line(&squares[3])?; // expect: 9
    let lists: [List<i64>; 2] = core::array::from_fn(|_| List::new());
    out.line(&lists[1].len())?; // expect: 0
    Result::Ok(())
}
```

## Indexing

`a.len()` is a measure, as a slice's is, and an intrinsic: its value is
`N`. So `index` and `index_mut` take `i: { i: usize | i < self.len() }`,
and `a[i]` needs that proved. In generic code `N` is a variable of the
logic, from 0 to `usize::MAX`, of which only what the program learns is
known:

```rust,error
fn first<const N: usize>(a: &[i64; N]) -> i64 { a[0] }
// error: can't prove `i < self.len()` for argument `i` of `index`
```

`N` may be 0. A test says what's needed: in `if N > 0 { a[0] } else { 0 }`
the checker knows `a.len() > 0`, as `a.len()` and `N` are the same
variable.

The logic follows an array as its length: `Val::Array(n)`, made from its
type wherever a value of it appears, and kept behind any reference to it,
which can't change it (A1). What its values are isn't followed.

## Taking one apart

A pattern `[a, b, c]` matches an array of exactly three values, each by
the pattern in its place, and moves them out, as a struct pattern does.
That's how an array of values that must be used up is used up, one by one:

```rust
struct Fd { n: i64 }

fn close(fd: Fd) -> i64 {
    let Fd { n } = fd;
    n
}

fn first_true(a: [bool; 2]) -> i64 {
    match a {
        [true, _] => 0,
        [false, true] => 1,
        [false, false] => 2,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with panic {
    let mut out = os.stdout;
    let [a, b] = [Fd { n: 3 }, Fd { n: 4 }];
    let y = close(b);
    let x = close(a);
    out.line(&(x + y))?;                   // expect: 7
    out.line(&first_true([false, true]))?; // expect: 1
    Result::Ok(())
}
```

> **Lemma A6.** An array pattern of `k` values only matches a `[T; k]`.

It's checked against the array's type, so a length that's a const
parameter isn't one, as it could be any:

```rust,error
fn one<const N: usize>(a: [i64; N]) -> i64 {
    let [x] = a;
    x
}
// error: this pattern is for an array of 1, but the value is `[i64; N]`
```

And so a `match` must cover each combination of the values, as for a
struct with that many fields, by the same exhaustiveness checking
(docs/02-adts.md). Since step 100 a `..` stands for the values that the
others don't name, `[first, ..]`, of an array whose length is a number
(docs/100-patterns.md); and since step 143 a slice has patterns too, by
its length, which may be any (docs/143-slice-patterns.md).

## What an array is

An array is its values, so it's whatever they all are:

> **Lemma A5.** `[T; N]` is `Discard`, `Copy` or `Eq` exactly when `T` is.

Dropping one drops each value, front to back (docs/20-destructors.md), so
an array of values that must be used up must be used up too; copying one
copies them, which `Copy` allows; `==` compares them index by index. A
derived impl of a struct that holds a `[T; N]` needs what it needs of
`T`. The borrow checker sees an array as its values too: a `[&'a i64; 2]`
is covariant in `'a`, as a `&'a i64` is, a `&mut [T; N]` invariant in
`T`, and a `&'a [&'b i64; 1]` a type only if `'b` outlives `'a`.

```rust,error
struct Fd { n: i64 }

fn main() {
    let _fds = [Fd { n: 1 }, Fd { n: 2 }];
}
// error: `_fds` is never used up, and its type, `[Fd; 2]`, isn't `Discard`
```

## How big a type can be

A value's bytes are counted in `usize`s and `isize`s: `size_of` gives
how many there are, a slice's `byte_len()` and length say it of a part,
and C counts an offset into one as a `ptrdiff_t`, an `isize`. So a type
whose values would take more bytes than the greatest `isize` is refused,
as Rust refuses one. A `usize` may be 32 bits wide (docs/11-integers.md),
and a program is checked once for every machine: the greatest `isize` is
a 32-bit machine's, 2147483647, on every machine.

```rust,error
fn main() {
    let _a: Option<[u64; 1000000000]> = Option::None;
}
// error: values of `[u64; 1000000000]` would take 8000000000 bytes on a 32-bit machine, more than its greatest `isize`, 2147483647
```

A length is a `usize` too, so one that's written, in a type or as a const
parameter's argument, must fit in 32 bits, as a `usize` literal must:

```rust,error
fn f<const N: usize>() -> usize { N }

fn main() {
    let _ = f::<4294967296>();
}
// error: `4294967296` may not fit in a `usize`, which may be 32 bits wide, whose values are then 0 to 4294967295
```

How many bytes a value takes is how the C backend lays it out
(docs/33-c-backend.md), on a machine whose `usize` is 32 bits and on one
whose is 64 (`src/size.rs`): an integer or a float its width; a `usize`,
an `isize`, a reference, a box and a function a word; a reference to a
slice or a `str` a word and a `uint64_t`; `()` and `bool` a byte, a
`char` 4; an array its length times its element's, or a byte if it's
empty; a struct, a tuple or a closure its fields one after another, each
at the first offset that's a multiple of its own alignment, all of it a
multiple of the greatest; an enum a 4-byte tag, then the most that a
variant's fields take. Every scalar is aligned to its size, as on each
64-bit machine T builds for, and on 32-bit ARM and RISC-V: where a
machine aligns less, as 32-bit x86 aligns a `u64` in a struct to 4, a
value takes no more.

So `Option<[u8; 2147483647]>` is refused, as its tag makes it 2147483652
bytes, and `[usize; 536870912]`, a 32-bit machine's 2^31 bytes; but
`[usize; 268435456]` is a type, of 2^30 bytes there and 2^31 on a 64-bit
machine, whose greatest `isize` is far greater.

> **Lemma A7.** Every type of a program that's checked takes at most
> 2147483647 bytes on a 32-bit machine and at most 2^63 - 1 on a 64-bit
> one, and every length in it is less than 2^32: of the types of its own
> code that are concrete as it's checked, and of every type of a copy as
> it's lowered.

It's of every type, wherever it is, not only of values made: a field's,
one behind a reference or a box, one named only as a type argument, as
`size_of::<T>()`'s, and a closure's, which holds what it captures, as C
has a struct for each. And it's said where a type's size is first known.
The checker looks at each type of the program's own code, each local's
and each that a statement names, each field's, variant's and function's
where it's declared, before any const is worked out but those written as
lengths, so that a const too big is never made (`check/sizes.rs`); `t
check` says it too. Lowering, for `t run`, `t build` and `t test`, looks
at every type of every copy, where a type parameter or a const parameter
has become what it is at a copy (`size::too_big`):

```rust,error
fn f<T: Copy>(x: T) -> usize {
    let a = [x; 1000000000];
    a.len()
}

fn main() {
    let _ = f(1u8);
    let _ = f(1u64);
}
// error: values of `[u64; 1000000000]` would take 8000000000 bytes on a 32-bit machine
```

Working out a const looks at what it makes at a copy's types too, before
it runs. On a 64-bit machine a value takes at most twice what it does on
a 32-bit one, as each scalar and its alignment do at most, so far less
than the greatest `isize` there; both are checked.

## Why it's sound

> A value of `[T; N]` is `N` values of type `T`; every length the checker
> knows of is the one the value has; and every index it proved is less
> than it.

A1 and A2 say the type tells the length: a value is made with as many
values as its type says, nothing changes how many, and a value can only
be used at an equal type, whose length is the same. So `len()`, which is
the type's length, is the value's, which is what the logic says of
`Val::Array` (A3, the measure's lemma M1 of docs/21-measures.md for an
array); in generic code, of the variable for `N`, which is one value for
the whole call, as the caller picked it. Indexing is then step 21's
argument: `index`'s refinement holds, so the intrinsic can't fail. Kinds
(A4) keep a length from standing where a type is, and back. A5 and A6 are
the ownership argument of structs (docs/05-ownership.md) for `N` fields,
which an array pattern names by position.

The interpreter checks it as it runs: an array is exactly its slots, an
array pattern of another length is "type soundness violated", and so is
an index out of range, as for slices; the intrinsics' refinements are
checked, `as_slice`'s `s.len() == self.len()` included; and a refinement
naming a const parameter is checked with the length the copy has.

A7 is what makes a length and a size what the program is told they are.
Every length is a `usize` on both machines, as `len()` says it is. Every
size is too, as it's less than the greatest `isize`: `size_of::<T>()`,
which counts a `Plain` type's bytes, at most its layout's, can't wrap,
as it did to 0 for `[u64; 2305843009213693952]`, whose bytes are 2^64,
before 0.132.4, where the interpreter called it the checker's mistake. And
C, which refuses a type over its `ptrdiff_t`, "array is too large", is
given none (retrospective 24).

## Design decisions worth noticing

- **Const parameters, now.** Without them no code could be generic over
  a length, and `Ring<T, N>` couldn't be written; they cost little, as a
  kind of type parameter, as effect parameters are.
- **No arithmetic on lengths.** `[T; N + 1]` would make type equality
  arithmetic, unification modulo a theory, and polymorphic recursion able
  to grow a length without end. Syntactic equality is the restriction
  that keeps the old arguments as they were.
- **No coercion to a slice.** `total(&a)` doesn't type; `as_slice()` says
  it, and inference stays simpler for it. Taken back since: `&a` is one from
  step 73, and a list's from step 146 (docs/146-lending-with-ref.md).
- **`N` is a value too.** In bodies and in refinements, so a struct can
  say what an index of its array is without an array to measure.
- **Only `usize`.** A const parameter is a length; its type is written,
  so others can come later without breaking any.
- **Patterns, of an exact length.** The one way to take apart an array of
  linear values. `..` stands for what's left, with no name, as its length
  would be worked out from the array's.
- **One limit on every machine, 2 GiB (owner's, 0.132.4).** A type
  bigger than a 32-bit machine's greatest `isize` is refused on a 64-bit
  one too, as a `usize` literal must fit in 32 bits there: a program
  that checks builds for a 32-bit machine unchanged, and values bigger
  than that are a `List`'s, whose length is known as it runs. Rust's
  limit is each machine's; raising T's later breaks no program, where
  lowering it would.

## Deliberately missing (coming later)

| Missing | Why it's missing | Step |
|---|---|---|
| `[x, rest @ ..]` of an array | a pattern whose rest is an array of a length computed from another; a slice's has it, `a.as_slice()` | 143, of a slice |
| `[T; N + 1]`, `[T; 2 * N]` | arithmetic on lengths, so type equality modulo it | — |
| refined const parameters, `const N: { n: usize \| n > 0 }` | what an instantiation must prove, at each use | — |
| `fn cap(&self) -> usize { N }` as a measure | a measure's body that names a const parameter, instantiated at each call | — |
| `&[T; N]` used as a `&[T]` | an implicit coercion, against inference's grain | 73 ✅ |
| an array's values, by index, in the logic | the theory of arrays, `select` and `store` | — |
| `map`, consuming an array value by value | moving out of each slot in turn, with what's left dropped if `f` panics | — |
| a value over 2 GiB, as `Box<[u8; 4294967295]>` on a 64-bit machine | one limit on every machine; a `List` holds as many as the machine does | — |

## Exercises

1. Write `fn reverse<const N: usize>(a: &mut [i64; N])` with `a.swap` and
   no `with panic`. What does each index need proved?
2. Why must `[v; n]` need `Copy` rather than `Discard`? Write what goes
   wrong with `[Box::new(1); 2]`.
3. Make `Ring` hold values that aren't `Copy`. What does `push` do with
   the value it writes over, and what does `new` start the buffer as?
4. Add `[T; N + 1]` by hand: what does unifying `[i64; N + 1]` with
   `[i64; 3]` have to solve, and with `[i64; M + 1]`?
5. Why is a length that's a const parameter not matched by `[x]`, even in
   a copy where it's 1? What would checking each copy cost?
6. Follow an array's values in the logic, as `select(a, i)` and
   `store(a, i, v)`. What would `a[0] = 1; a[0] == 1` need?

## Reading

- Hongwei Xi and Frank Pfenning, *Dependent Types in Practical
  Programming* (1999): indices in types, lengths among them, decided by
  constraint solving, as DML does.
- Hongwei Xi, *Applied Type System* (ATS): arrays whose lengths are in
  their types, and proofs of the indices.
- The Rust RFC 2000, *Const generics* (2017): const parameters, and why
  arithmetic on them was left out.
- John McCarthy, *Towards a Mathematical Science of Computation* (1962):
  the theory of arrays, `select` and `store`.
- Aaron R. Bradley, Zohar Manna and Henny B. Sipma, *What's Decidable
  About Arrays?* (2006): which properties of arrays a solver can decide.
