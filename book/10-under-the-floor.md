# 10. Under the floor

Every program so far has stood on the checker. An index was in range because it was proved, a
file was reached because it was handed over, and nothing in nine chapters could be got wrong in
a way that `t` wouldn't see.

This chapter goes under that floor. Its program finds the primes below a hundred with the sieve
of Eratosthenes, and keeps its marks in memory that the checker knows nothing about: bytes
that the C library's allocator hands out, at an address.

```text,finished
$ t main.t
2 3 5 7 11 13 17 19 23 29 31 37 41 43 47 53 59 61 67 71 73 79 83 89 97
```

Nobody would write it this way. A `List<bool>` does the job, as it did for Life. But a `List`
is itself written in T, on memory just as raw, and every C library a program will ever want,
a database or a window or a codec, comes in by the door this chapter opens.

It's here for two words. `unsafe` marks what's taken on trust: the places where the programmer
knows something the checker can't check, and says so. And `export` marks what's promised to
strangers: the part of a package that other people's code may count on. They belong together,
as the way to live with `unsafe` is to keep it small, behind a promise that's checked.

## Two packages

Until now a program was a file, or in chapter 5 two. This one is two *packages*, a library and
a program that uses it:

```text
main.t          the program
t.toml          what it depends on
bytes/
  lib.t         the library
```

A package is what's checked and handed on as a whole. A library is one that starts in a file
called `lib.t`, and what it lets other packages see is its interface. The program says where
the library is, in the `t.toml` beside its `main.t`:

```toml,file=t.toml
libraries = ["std"]

[dependencies]
bytes = { path = "bytes" }
```

`bytes` is the name the program will know the library by, at the start of a path, as it knows
`std` and `core`. `t` looks for a `t.toml` beside a program that starts in a file called
`main.t`, as chapter 5's had to be for its module. And a program with a `t.toml` says which of
T's own libraries it uses besides `core`: this one, `std`, for `main`'s `os`. One that used a
`List` or a `String` would say `libraries = ["alloc", "std"]`, and be refused with a message
that says so until it did. Without a `t.toml`, a program has all three.

## A call into C

C's allocator is two functions. `calloc(count, size)` gives the address of memory for `count`
things of `size` bytes each, all zero, or the null address if there's none to be had. `free`
takes it back. A T program can call them once it has said what they look like:

```rust,file=bytes/lib.t,part=c
//! Bytes: a row of bytes in memory of C's, all 0 to start with.

use core::ffi::Ptr;

extern fn calloc(count: usize, size: usize) -> Ptr<u8> with alloc;
extern fn free(memory: Ptr<u8>);
```

```rust,file=bytes/lib.t,part=bytes
/// `len()` bytes, in memory that C's `calloc` gave.
export struct Bytes { start: Ptr<u8>, len: usize }

impl Bytes {
    /// `len` bytes, all 0, or `None` if there's no memory for them.
    export fn new(len: { n: usize | n > 0 }) -> Option<Bytes> with alloc {
        let start = calloc(len, 1);
        if start.is_null() { None } else { Some(Bytes { start, len }) }
    }
}
```

An `extern fn` with no body is a function that's somewhere else, written in C, under that
name. A `Ptr<u8>` is an address where a `u8` may be. It's a number, really, and T will carry it
about, compare it with null and hand it back to C, and that's all it will do unasked.

The declaration is C's, said in T's types:

| In C | In T |
| --- | --- |
| `int`, `unsigned` | `i32`, `u32` |
| `size_t` | `usize` |
| `float`, `double` | `f32`, `f64` |
| `char *`, `void *`, a pointer to a `T` | `Ptr<u8>`, `Ptr<u8>`, `Ptr<T>` |
| `(void)`, no parameters | `()` |
| a `void` result | no `->` |

Its effects are said too. `calloc` allocates, so it says `with alloc`, and then so must `new`,
which is how a function that promised `with {}` is kept from calling it by accident. `free`
says none, as dropping a value never does.

```text
$ t check bytes/lib.t
type error: `calloc` is unsafe, but it isn't in an `unsafe` block, and `new` doesn't say `with unsafe`
  --> bytes/lib.t:14:21
   |
14 |         let start = calloc(len, 1);
   |                     ^^^^^^^^^^^^^^
   = help: say `with {alloc, unsafe}`
```

The checker has read every function this book has called. It can't read `calloc`. What the
declaration says, two numbers in and an address out, is all it knows, and it has no way to tell
whether that's even true of the C function of that name. So calling it is `unsafe`: an effect,
like `panic` and `alloc`, that means *whoever calls this has something to see to that the
checker can't check*. Here that begins with the declaration itself. Nothing compares it with
C's, so a `u32` where C has a `size_t`, or an effect left out, is a mistake that `t` will never
mention.

There are two answers. `new` could say `with unsafe`, and pass the duty on to its own callers.
Or it can take the duty on itself, in an `unsafe` block, which says: I have seen to it, here.
A comment that starts `// SAFETY:` says how, and `t` warns of a block that hasn't one.

## A type around it

An address and a count aren't yet anything a program can use. What it wants is a slice, which
is the same two things with promises attached: the address is of that many values, they stay
there while the slice does, and nobody else writes them meanwhile. `Ptr`'s `slice` makes one,
and it's `unsafe` in its turn, as those promises are the caller's to keep.

So the library keeps them, once, for every program that will use it:

```rust,file=bytes/lib.t,part=bytes
/// `len()` bytes, in memory that C's `calloc` gave, and `free` takes back
/// when they're dropped.
export struct Bytes { start: Ptr<u8>, len: usize }

impl Bytes {
    /// `len` bytes, all 0, or `None` if there's no memory for them.
    export fn new(len: { n: usize | n > 0 }) -> Option<{ b: Bytes | b.len() == len }> with alloc {
        // SAFETY: `calloc` takes any two numbers, and gives back the start
        // of that much memory, or null.
        let start = unsafe { calloc(len, 1) };
        if start.is_null() { None } else { Some(Bytes { start, len }) }
    }

    /// How many bytes there are.
    #[measure]
    export fn len(&self) -> usize { self.len }

    /// The bytes, to read.
    export fn as_slice(&self) -> { s: &[u8] | s.len() == self.len() } with {} {
        // SAFETY: `start` is what `calloc` gave for `len` bytes, which are
        // there until `discard`, and nothing has their address but this.
        unsafe { self.start.slice(self.len) }
    }

    /// The bytes, to change.
    export fn as_mut_slice(&mut self) -> { s: &mut [u8] | s.len() == old(self.len()) }
    with {}
    ensures
        self.len() == old(self.len()),
    {
        // SAFETY: as `as_slice`, and the slice has the `Bytes` to itself
        // while it lives, as it's lent `&mut`.
        unsafe { self.start.slice_mut(self.len) }
    }
}
```

```rust,file=bytes/lib.t,part=discard
impl Discard for Bytes {
    fn discard(self) {
        let Bytes { start, len: _ } = self;
        // SAFETY: `start` is what `calloc` gave, freed this once: the
        // `Bytes` is used up, so nothing reads it after.
        unsafe { free(start) }
    }
}
```

```text
$ t check bytes/lib.t
```

(Where a signature is too long for a line, `t fmt` puts its `with` and its `ensures` on lines
of their own, as in `as_mut_slice`.)

Four `unsafe` blocks, each a line long, and each with its reason. Read the reasons as claims,
because that's what they are. Nothing but the author stands behind them.

What makes them true, and keeps them true, is everything else in the file, which is ordinary T
and checked as always:

- `start` and `len` are the struct's own. No other package can make a `Bytes` from an address
  it thought up, or change the `len` of one. So "`start` is what `calloc` gave for `len`
  bytes" is settled in `new`, the only place a `Bytes` is made.
- `as_slice` borrows the `Bytes`, and the slice it gives can't outlive that loan. That's
  lending, from chapter 3, and it's why the bytes are still there while anyone can read them.
- `as_mut_slice` takes `&mut self`, so there's one such slice at a time, and no other reader.
- `impl Discard` is the other way for a type to be `Discard`. Chapter 9 said that a value of
  such a type may be dropped; this says what happens when it is. `discard` takes the `Bytes`
  itself, so it runs once, after every loan is over, and the memory goes back to C. A file of
  chapter 8's closed itself the same way.

The checker can't prove that memory is there. But given four small claims about C, it proves
that no program using this type can misuse it, and that's the whole craft of `unsafe`: a few
lines to trust, inside a type that leaves its users nothing to get wrong.

## Promised to strangers

`pub`, in chapter 5, let the modules of one program use each other's things. `export` is for
other packages, and it's a bigger word. Whoever wrote this library may never see the programs
that use it, and can't check them again when the library changes. So what's exported is a
promise, and the checker treats it as one.

An exported function says its effects. Inside a package, a function with no `with` has its
effects worked out from its body, as every chapter has relied on. An exported one with no
`with` has *none*, and is held to that: the slices say `with {}` to be plain about it, and
`new` says `with alloc`. A body that
began to panic, in the library's next version, would be refused in the library, and not
discovered by the programs that use it.

The refinements in an exported signature are part of the promise too, in both directions.
`new` asks for a `len` above 0 and gives a `Bytes` of that `len()`. The slices are as long as
the `Bytes` they come from. The next section's program has no other reason to believe its
indexes are good.

And what isn't exported is nobody's business. The fields have no `export`, which is why the
list above could say "no other package".

## The sieve

To find the primes: write down the numbers, and go through them from 2. A number that isn't
crossed out is prime: cross out its multiples. Here the numbers are the indexes of the bytes,
and a byte that's still 0 isn't crossed out.

```rust,file=main.t
//! The primes below a hundred, by the sieve of Eratosthenes.

use bytes::Bytes;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let Some(mut crossed) = Bytes::new(100) else {
        return out.line("primes: no memory");
    };
    let sieve = crossed.as_mut_slice();
    for i in 2..sieve.len() {
        if sieve[i] == 0 {
            out.put(&f"{i} ")?;
            let mut j = i * i;
            while j < sieve.len() {
                sieve[j] = 1;
                j += i;
            }
        }
    }
    out.line("")
}
```

```text
$ t main.t
2 3 5 7 11 13 17 19 23 29 31 37 41 43 47 53 59 61 67 71 73 79 83 89 97
```

(The crossing out starts at `i * i`, as the smaller multiples of `i` have a smaller factor, and
went with that.)

There's no `unsafe` in this file, and nothing in it is taken on trust. `sieve` is a slice like
any other, `sieve[i]` and `sieve[j]` are proved as chapter 2's index was, and when `crossed`
goes out of scope the memory is freed without a word here. The program can't tell that its
bytes came from C, and can't do anything to them that it couldn't do to a list.

## What trust costs

Change one character in the library: ask `calloc` for `len / 2` bytes. `t check` has nothing to
say. The comment above the line is now false, the type's `len` is twice what's there, and the
sieve, proved correct against that `len`, writes past the end of its memory. What happens then
is C's kind of trouble: a crash if you're lucky, a wrong prime, or nothing you can see until
another day.

That's the price, and it's why the word is `unsafe` and not something more polite. So:

- Keep it few lines, and behind a type whose fields are its own.
- Say why each block is right, in its `// SAFETY:` comment, as a claim someone can check
  against the C function's documentation.
- When something happens that the checker said couldn't, look there first.

T's interpreter, `t --interp`, runs a program while checking again everything the checker
proved, and it's a second opinion worth having on `unsafe` code that's written in T. It can't
follow a call into C, and stops at one.

The standard library is built the way `Bytes` is. `List` and `String` stand on one small type
of raw memory, [`alloc/raw.t`](../alloc/raw.t), whose every `unsafe` method says what it asks;
above that the code is checked like yours.

## What this book left out

A good deal, on purpose. Where to find it:

- Numbers with a point, `f32` and `f64`, and their mathematics, which T rounds correctly:
  [floats](../docs/101-floats.md).
- More of C: strings, addresses of your own values, libraries to link, and functions that C
  can call: [`extern fn`](../docs/40-extern.md) and [pointers, C strings and C
  libraries](../docs/112-ffi.md).
- Programs with no operating system under them: [freestanding](../docs/39-freestanding.md).
  And functions that run on a graphics card: [kernels](../docs/114-kernels.md).
- `static`s, and the effect `global`: [statics](../docs/38-statics.md).
- Traits with types and effects of their own, and the laws a trait can state:
  [associated types](../docs/06b-associated-types.md) and [iterator
  laws](../docs/88-iterator-laws.md).
- Everything else, and all of the above in order: [the reference](../docs/reference.md).

## What this chapter used

- `unsafe`, as an effect and as a block: [effects](../docs/reference.md#effects), in the
  reference, and [unsafe code and raw memory](../docs/09-unsafe.md).
- `Ptr`: [`core/ffi.t`](../core/ffi.t), where each `unsafe` method says what it asks.
- Packages, `lib.t` and `t.toml`: [packages](../docs/26-packages.md). `export`:
  [visibility and modules](../docs/reference.md#visibility-and-modules).
- A `discard` of a type's own: [destructors](../docs/20-destructors.md).

## Exercises

1. Take the `// SAFETY:` comment off one block. What does `t check bytes/lib.t` say?
2. In `as_slice`, hand `slice` `self.len + 1`. The checker does catch this one. What caught
   it, and why couldn't the same thing catch `calloc(len / 2, 1)`?
3. Add `export fn sum(&self) -> u64`, which adds the bytes up, with no `with`. What does the
   checker say? Take the `export` off and it's content. Why the difference?
4. Give the program a second `Bytes` and copy the first into it, a byte at a time. Then try to
   have two `as_mut_slice()`s of one `Bytes` at once.
5. Print how many primes there are below a million, in place of the primes. Nothing in the
   library changes, and `main.t` still has no `unsafe`. Which of the library's promises does
   the new `main.t` lean on?
6. C's `abs` takes an `i32` and gives one back. Declare it, call it on -7, and print what it
   gives. Then call it on the least `i32`, and read what C's documentation says of that.
