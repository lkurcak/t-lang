# 1. A table of powers

This chapter's program prints the powers of two, for as long as they fit in the integer that
holds them:

```text,finished
$ t powers.t
 0                    1
 1                    2
 2                    4
 3                    8
...
62  4611686018427387904
63  9223372036854775808
```

The last row is the largest power of two that a 64-bit integer holds. The program is fourteen
lines, and it's here less for its table than for three things that T does its own way: every
integer says how big it is, arithmetic gives the right number or stops the program, and a
function can promise that it won't stop it. First, though, the smallest program there is.

## Hello

```rust,file=hello.t
fn main(mut os: std::Os) -> Result<(), std::io::Error> { os.stdout.line("Hello, T!") }
```

Put that in a file, `hello.t`, and give it to `t`:

```text
$ t hello.t
Hello, T!
```

`t` checks the program, compiles it, and runs it. (The [README](../README.md#install) says how to
install `t`. It compiles through C, so it wants a C compiler on the machine. `t --interp hello.t`
runs the program in T's interpreter, which is slower and wants none, and `t check hello.t` checks
it without running it.)

A program starts at its function `main`. A function is written `fn`, then its name, its
parameters between parentheses, `->` and the type of what it gives back, and its body between
braces.

`main` has one parameter, `os`, of the type `std::Os`: the operating system, as much of it as a
program sees. The output is in it, and so are the input, the files, the program's arguments and
the clock. Nothing else in T reaches them. There is no `print` that works from anywhere: whatever
writes was handed something to write to, and it all starts in the `os` that `main` is handed.
Chapter 8 makes something of that. The `mut` in front of `os` says that it will change, as a
stream in it does when it's written to. What's declared without `mut` keeps the value it was
given.

`os.stdout` is the output stream in `os`, and `os.stdout.line("Hello, T!")` calls `line`, a
function that belongs to the stream, on it. It writes its argument and ends the line.

Writing can fail: the disk is full, or whoever was reading has gone away. So `line` gives back a
`Result`, which is either `Ok(())`, it worked, or `Err(e)`, it didn't, and `e` says why. `main`
gives back the same, which is what its first line says after the `->`: a
`Result<(), std::io::Error>` is `()`, nothing, when all went well, or an error from
`std::io`. A block's value is its last expression, when no semicolon follows it, so `main` here
gives back whatever `line` gave. If that's an `Err`, the error is printed and the program ends
with a status that says it failed.

(A stream doesn't write each line as it's given it. It keeps them and writes many at once,
which is faster, so a failure may come later than the `line` that was lost: at the latest as
the program ends, when `t` writes what's left and says so if it can't. `os.stdout.flush()`
writes what's kept there and then, and gives the `Result` of that.)

## The table, first try

Each power of two is twice the one before, so the table needs a variable for the power, a loop,
and a line printed each time round:

```rust,file=powers.t
fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let mut p: u64 = 1;
    for n in 0..64 {
        os.stdout.line(f"{n} {p}")?;
        p = p * 2;
    }
    Ok(())
}
```

A `let` gives a name to a value. `let mut p: u64 = 1;` declares `p`, which will change, with its
type written: a `u64`, an unsigned integer of 64 bits. `for n in 0..64` runs its body with `n` as 0, then 1, and so on up to 63: a range `a..b`
stops before `b`, and `a..=b` includes it.

`f"{n} {p}"` is a format string, a text with holes in it. Each `{..}` holds an expression, and
the text has its value there.

The `?` is new too. `line` gives back a `Result`, and now that the call isn't the last thing in
`main`, something has to be done with it. `?` does the usual thing: if the result is an `Err`,
`main` ends there and gives back that error; if it's `Ok`, the program goes on. And as `main`
no longer ends with a call of `line`, it says for itself that all went well: `Ok(())`.

```text
$ t powers.t
type error: cannot infer the type of this range's ends; nothing here says what it is, so write it after one of them, as in `0usize..3`
 --> powers.t:3:15
  |
3 |     for n in 0..64 {
  |               ^
```

The program didn't run. Every integer in T has a type that says how many bits it has and whether
it can be negative, and T doesn't choose one:

| Type | Holds |
|---|---|
| `u8` | 0 to 255 |
| `u16` | 0 to 65,535 |
| `u32` | 0 to 4,294,967,295 |
| `u64` | 0 to 18,446,744,073,709,551,615 |
| `i8`, `i16`, `i32`, `i64` | as many bits, half the values below zero: an `i8` is -128 to 127 |
| `usize`, `isize` | as wide as the machine's addresses, so 64 bits on most machines |

`p` has its type written. A number written in the program takes its type from where it's used:
the `1` that `p` starts as is a `u64`, and so is the `2` it's multiplied by. But `n` is only
printed, and anything can be printed. In C it would be an `int`, because C has a usual integer.
T has none, and the message says what to do: write the type after one of the numbers, `0u32..64`.

The types don't mix, either. `p * n`, a `u64` times a `u32`, is refused, with "expected `u64`,
found `u32`", and `p * n as u64` says what's meant: `as` converts a number to another type. (It
binds tighter than arithmetic, so that's `p * (n as u64)`.)

With the range's type said, the program runs:

```rust,file=powers.t
fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let mut p: u64 = 1;
    for n in 0u32..64 {
        os.stdout.line(f"{n} {p}")?;
        p = p * 2;
    }
    Ok(())
}
```

```text
$ t powers.t
0 1
1 2
2 4
3 8
4 16
5 32
6 64
7 128
8 256
9 512
10 1024
11 2048
12 4096
13 8192
14 16384
15 32768
16 65536
17 131072
18 262144
19 524288
20 1048576
21 2097152
22 4194304
23 8388608
24 16777216
25 33554432
26 67108864
27 134217728
28 268435456
29 536870912
30 1073741824
31 2147483648
32 4294967296
33 8589934592
34 17179869184
35 34359738368
36 68719476736
37 137438953472
38 274877906944
39 549755813888
40 1099511627776
41 2199023255552
42 4398046511104
43 8796093022208
44 17592186044416
45 35184372088832
46 70368744177664
47 140737488355328
48 281474976710656
49 562949953421312
50 1125899906842624
51 2251799813685248
52 4503599627370496
53 9007199254740992
54 18014398509481984
55 36028797018963968
56 72057594037927936
57 144115188075855872
58 288230376151711744
59 576460752303423488
60 1152921504606846976
61 2305843009213693952
62 4611686018427387904
63 9223372036854775808
runtime error: integer overflow
 --> powers.t:5:13
  |
5 |         p = p * 2;
  |             ^^^^^
```

## Right, or stopped

All 64 rows are there, and they're right. Then the program stopped, at the multiplication. Having
printed 2 to the 63rd, it doubled `p` once more, for a row it was never going to print, and 2 to
the 64th is one more than a `u64` holds.

In C the same line leaves 0 in `p`, and nothing says so. T's arithmetic has one rule: `+`, `-`,
`*`, `/` and `as` give the number that arithmetic says, or the program stops. There's no third
way, in which it goes on with a number that's wrong. (Where wrapping round is what's wanted, in a
hash or a checksum, `core::num::wrapping_mul` and its like say so by name.)

Stopping like this is called a *panic*. The program ends there, says what happened and at which
line, and its exit status is 101. Nothing after that line runs.

The width is the type's, and nothing else decides it: with `p` a `u8`, the same program prints
eight rows, up to 128, and stops at the same line.

A panic isn't what a table of powers should end with, but look at what the rule did for us. The
mistake was found on the first run, at its own line. It was a mistake that changed nothing in
the output, and in most languages it would still be there.

And `t check powers.t` has nothing to say about this program, before or after: it's a correct
T program. One that may stop is, unless it says otherwise.

## Functions, and what a call may do

To see how a program says otherwise, give the doubling a name:

```rust
fn double(p: u64) -> u64 { p * 2 }

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    os.stdout.line(double(21)) // expect: 42
}
```

`double` is a function of one parameter, `p`, a `u64`, and it gives back a `u64`: the value of
its body, `p * 2`. `double(21)` calls it. (A comment starts at `//`. One that says `expect:`, in
this book, is what its line prints: the book's programs are run when T is tested, and what they
print is compared with what the book says.)

What may a call of `double` do? Give back twice its argument, or, given more than half the
greatest `u64`, stop the program. T knows that. What a call may do besides giving back a result
is part of every function's type: its *effects*. Stopping the program is the effect `panic`.
When a function's first line doesn't say its effects, T works them out from its body, so `double`
in full is

```rust
fn double(p: u64) -> u64 with panic { p * 2 }
```

and written either way it's the same function. Effects go after the result's type, after `with`.

The opposite is the one worth writing. `with {}`, no effects, is a promise: a call does nothing
but work out its result, so it can't stop the program. T holds a function to what it says:

```rust,file=double.t
fn double(p: u64) -> u64 with {} { p * 2 }

fn main(mut os: std::Os) -> Result<(), std::io::Error> { os.stdout.line(double(21)) }
```

```text
$ t double.t
type error: `*` may panic, but `double` doesn't say `with panic`
 --> double.t:1:36
  |
1 | fn double(p: u64) -> u64 with {} { p * 2 }
  |                                    ^^^^^
  = help: say `with panic`
  = help: or drop the `with`: it isn't exported, so it can have its body's effects
  = note: required condition: 0 <= 2 * p && 2 * p <= 18446744073709551615
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: 0 <= p; p <= 18446744073709551615
```

This program only ever doubles 21, and it would have run. It's refused all the same, before it
runs, because the promise isn't about the calls this program makes. It's about `double`, for
any argument its type allows.

The notes say how the checker got there. `required condition` is what would have to be true for
the `*` to be safe: twice `p`, between 0 and the greatest `u64`. `known here` is what the checker
knows about `p` at that line: it's between 0 and 18446744073709551615. That is `p`'s type, and
nothing more. An integer's type is a fact about it, the first one the checker has, and here the
only one. It isn't enough, as `p` may be the greatest `u64` there is.

The note between them is the checker being exact about its own claim. It hasn't found an
argument that breaks `double`. It has failed to show there's none.

The two lines of help are the ways out that keep the body: say `with panic`, or say nothing and
let T work it out. Either is fine. Most functions never say `with {}`. It's there for the ones
that should never stop the program, and then the checker has to be given more to go on. A
narrower type does it:

```rust
fn double(p: u32) -> u64 with {} { p as u64 * 2 }

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    os.stdout.line(double(21)) // expect: 42
}
```

A `u32` is at most 4,294,967,295, and twice that fits a `u64` with room to spare. The checker
can do that sum, and this `double` keeps its promise. The other way to give it more is a test,
and the table has a use for one.

## Until they stop fitting

The first try went wrong by working out a power it had no room for. So it should ask first.
Twice `p` fits when `p` is no more than half the greatest `u64`, which is a thing a program can
say:

```rust,file=powers.t
use core::num::greatest;

fn main(mut os: std::Os) -> Result<(), std::io::Error> with {} {
    let mut p: u64 = 1;
    for n in 0u32..64 {
        os.stdout.line(f"{n:>2} {p:>20}")?;
        if p > greatest::<u64>() / 2 {
            break;
        }
        p = p * 2;
    }
    Ok(())
}
```

```text
$ t powers.t
 0                    1
 1                    2
 2                    4
...
62  4611686018427387904
63  9223372036854775808
$ t check powers.t
```

`greatest` is a function from `core`, the library every T program has. The `use` at the top lets
the program call it by its last name alone. It gives the greatest value of an integer type, and
which type goes between `::<` and `>`.

`if` runs its block when its condition holds, and `break` leaves the loop. So when `p` is more
than half the greatest `u64`, its row is the last. On every other path to `p * 2`, `p` is at most
that half, and the checker knows it, because the `if` just said so. With that fact it can do
what it couldn't do for `double`: show that twice `p` fits.

That's why `main` can say `with {}`, and `t check` accepts it. The first try was a program that
happened to stop one line after it was done. This one is known not to stop anywhere short of its
end, whatever happens.

Almost whatever. The writing can still fail. But a `line` that fails gives back an `Err`, which
is a value like any other, and `?` hands it to whoever called `main`. A failure that's a value
is no effect: somebody gets it, and decides. `with {}` rules out the other kind, where nobody
does.

Two smaller things. `{n:>2}` in the format string writes `n` to the right of a space two wide,
and `{p:>20}` does the same for `p` in twenty, which lines the columns up. And the `64` in the
range no longer decides where the table ends. It only has to be big enough. Make both `u64`s
`u8`s and the table ends at 128 with no other change. The checker never knew that the 64th row
was the last one: for that it would have to know that `p` is 2 to the `n`, and nothing told it.
It didn't need to. What it needed was a fact about `p`, and the `if` is where the program says
it.

## What this chapter used

- `main`, `std::Os`, and running a program:
  [programs and types](../docs/reference.md#programs-and-types), in the reference.
- The integer types, literals and their suffixes, `as`, and arithmetic that's right or panics:
  [programs and types](../docs/reference.md#programs-and-types) again.
- Format strings, their holes and widths: the same section.
- `with`, `panic`, and effects a function doesn't write:
  [effects](../docs/reference.md#effects).

## Exercises

1. Make the table one of powers of three. Then make it hold its powers in an `i32`. How many
   rows does each have?
2. Write `fn square(n: u32) -> u64` so that it can say `with {}`, and print the squares of 0 to
   10 with it. Then give it a `u64` parameter. Which line of the message changes?
3. Move the test into a function, `fn fits(p: u64) -> bool`, that says whether `p` can be
   doubled, and call it in the `if`. `main` can no longer say `with {}`. Read the message for
   what the checker knows about `p` now, and compare it with what the `if` told it before.
   (Chapter 5 is about what a function can tell its caller.)
4. Write `fn last(base: u64) -> u64 with {}`, the largest power of `base` that fits a `u64`. T
   has a question about `base`; answer it with a test. Then find the `base`, other than the one
   T asked about, for which `last` never comes back. `with {}` is no promise that a function
   ends.
