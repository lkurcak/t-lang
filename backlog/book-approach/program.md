[← T's book: which shape?](../book-approach.md)

*A sample of "A program a chapter": its chapter 2, whole. Chapter 1 printed a table of powers of
two, so the reader has seen `main` and its `Os`, `let`, `for` over a range, functions, format
strings, arithmetic that stops the program rather than wrap, and `with`, what a function says it
may do.*

# 2. Counting letters

This chapter's program reads a text and says how often each letter is in it:

```text
$ echo "Tea for two, and two for tea." | t letters.t
a ### 3
d # 1
e ## 2
f ## 2
n # 1
o #### 4
r ## 2
t #### 4
w ## 2
```

It needs a place for twenty-six counts, a way from a letter to its count, and the text. We take
them in that order, and the second is where T first says no.

## Twenty-six counts

An array is a row of values of one type, and how many there are is part of its type: `[u32; 26]`
is twenty-six `u32`s, and `[0u32; 26]` makes one, every value 0. `counts[i]` is the one at index
`i`, counting from 0. An index is a `usize`, the unsigned integer as wide as the machine's
addresses.

A `char` is a character, and `c as u32` is its number: 97 for `a`, 98 for `b`, and so on up to
122 for `z`. So a letter's distance from `a` is an index for it. Here is the count, of a text
written into the program for now, and a last line that prints what was counted for `t`, letter
19:

```rust,error
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let text = "tea for two";
    let mut counts = [0u32; 26];
    for c in text.chars() {
        let i = (c as u32 - 'a' as u32) as usize;
        counts[i] += 1;
    }
    out.line(&counts[19])
}
// error: can't prove `i < self.len()` for argument `i` of `index_mut`
```

`text.chars()` gives a string's characters one at a time, and the `for` runs its body with each.
The loop reads as it would in most languages, and in most of them it compiles. T doesn't run it:

```text
type error: can't prove `i < self.len()` for argument `i` of `index_mut`
 --> letters.t:7:16
  |
7 |         counts[i] += 1;
  |                ^
  = note: required condition: i <= 25
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: i == c - 97; 0 <= c && c <= 1114111 && (c <= 55295 || 57344 <= c); 0 <= c; c <= 1114111; 0 <= i; i <= 2 * core::num::greatest::<isize>() + 1
```

## What the checker said

The message is worth reading slowly once, as every refusal of this kind has the same parts.

The first line says what was asked, and by whom. `counts[i] += 1` changes a slot of the array,
and getting at a slot to change is a call of a function, `index_mut`. That function asks
something of its argument: `i < self.len()`, an index below the array's length. A function in T
can ask things of its arguments (chapter 5 writes some), and what it asks is proved where it's
called, before the program runs.

`required condition` is the same question about this call. The array is 26 long, so: `i <= 25`.

`known here` is all the checker knows of the numbers in the question, at that line. `i == c - 97`
is where `i` came from. `0 <= c && c <= 1114111` is all it has about `c`: it's a character, any
character. (The gap in the middle is a stretch of numbers that aren't characters.) Nothing says
`c` is a letter, because nothing in the program says so.

And the note between them is the checker being careful about its own claim: it hasn't shown the
index is out of range, only failed to show it's in. This time the index really can be out of
range. `{` is character 123, which makes `i` 26, one past the end. In C that line would add one
to whatever sits in memory after the array. T has nothing to run there: an index is proved, or
the program doesn't start.

The text here has no `{`, but it has two spaces, and a space is character 32. Then `c - 97` isn't
a `u32` at all, and the subtraction stops the program, as chapter 1's table stopped at 2 to the
64th. So the line has two ways to go wrong, and T treats them differently. Arithmetic that can't
give the right number stops the program, and a function that hasn't promised otherwise is
allowed to: `main` here says no `with`, so it may. An index out of range has no such way out.
`index_mut` asks for one in range, and what a function asks is never left for the run to find
out.

## Saying what we know

There is no way to tell the checker "trust me, it's a letter". What it wants is for it to be
true, and it isn't, yet: the program has to do something about a character that's no letter.
Skipping it will do:

```rust
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let text = "tea for two";
    let mut counts = [0u32; 26];
    for c in text.chars() {
        if 'a' <= c && c <= 'z' {
            let i = (c as u32 - 'a' as u32) as usize;
            counts[i] += 1;
        }
    }
    out.line(&counts[19]) // expect: 2
}
```

Inside the `if`, the checker knows what its condition says: `c` is at least 97 and at most 122.
So `c - 97` is at least 0, and the subtraction can't stop the program; and it's at most 25, which
is what `index_mut` asked. The line it refused it now proves, and the subtraction above it too,
from a test the program needed anyway.

That's most of what working with T's checker is. It asks a question; the answer is a fact; and a
fact comes from the program. This one came from a condition. Before the chapter is out another
comes from a loop's range, and later chapters get them from types and from what other functions
promise.

`counts[19]` in the last line needed no `if`: 19 is below 26, and the checker can count.

## A function of its own, and what may still go wrong

Counting is one job and printing another, so the count gets a function. While we move it, capital
letters can count too: `to_ascii_lowercase` gives `t` for `T` and leaves every other character
as it was.

```rust
fn tally(text: &str) -> [u32; 26] {
    let mut counts = [0u32; 26];
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if 'a' <= c && c <= 'z' {
            let i = (c as u32 - 'a' as u32) as usize;
            counts[i] += 1;
        }
    }
    counts
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let counts = tally("Tea for two");
    out.line(&counts[19]) // expect: 2
}
```

`&str` is a string someone else owns, lent to `tally` to read; chapter 3 is about lending. The
second `let c` makes a new `c` that hides the first, which is fine in T, and common.

Chapter 1 ended with `with {}`, a function's promise that a call of it does nothing but work out
its result: it can't stop the program. Can `tally` make it? Write it and the checker answers:

```rust,error
fn tally(text: &str) -> [u32; 26] with {} {
    let mut counts = [0u32; 26];
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if 'a' <= c && c <= 'z' {
            let i = (c as u32 - 'a' as u32) as usize;
            counts[i] += 1;
        }
    }
    counts
}
// error: `+=` may panic, but `tally` doesn't say `with panic`
```

```text
type error: `+=` may panic, but `tally` doesn't say `with panic`
 --> letters.t:7:13
  |
7 |             counts[i] += 1;
  |             ^^^^^^^^^^^^^^
  = help: say `with panic`
  = help: or drop the `with`: it isn't exported, so it can have its body's effects
  = note: required condition: the result of `+` must fit in `u32`
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
```

It's the count itself. A `u32` holds up to 4,294,967,295, and on a 64-bit machine a text can have
more `e`s than that. The checker is right again, and this time the honest answer isn't a test. No
letter count needs to go on past four billion; it needs to not print a wrong number if it ever
gets there. So we take the help's second offer and drop the `with {}`: `tally` may stop the
program, and its type says so, as T works out what a function may do when it doesn't write it.

It's worth knowing exactly what was left unproved, and `t` will list it. With
`#![warn(implicit_panics)]` as the file's first line, `t check` warns of each operation that may
stop the program. For this program it names one, the `+=`. The subtraction, the `as` conversions
and the index aren't on the list: they can't.

## The text

A program in T reaches the world only through what `main` is handed. Chapter 1 wrote to
`os.stdout`; the text to read comes from `os.stdin`:

```rust,fragment
let mut stdin = os.stdin;
let mut text = String::new();
stdin.read_to_string(&mut text)?;
```

A `String` is text that can grow. It comes from the library `alloc`, as everything that asks the
system for memory does, and `use alloc::string::String;` at the top of the file lets the program
call it `String`. `read_to_string` reads all there is and adds it to `text`. `&mut text` lends
`text` to it to change, where `&` would lend it only to read, and the `?` is chapter 1's:
if reading fails, `main` ends there with the error.

## The bars

Printing goes through the counts in order, so the index comes from a range:

```rust,fragment
for i in 0..counts.len() {
    let n = counts[i];
    if n > 0 {
        let letter = (b'a' + i as u8) as char;
        out.put(&f"{letter} ")?;
        for _ in 0..n {
            out.put("#")?;
        }
        out.line(&f" {n}")?;
    }
}
```

No `if` guards `counts[i]` here, and none is needed. In `for i in 0..counts.len()` the checker
knows `i` is below `counts.len()`, because that's what the range gives: the fact comes from the
loop. It serves twice. `b'a'` is the letter `a` as a `u8`, 97, and `b'a' + i as u8` goes back
from an index to its letter; with `i` below 26, `i` fits a `u8` and the sum is at most 122.

`put` writes without ending the line, and `line` ends it. `for _ in 0..n` runs `n` times with no
use for the number.

## The whole program

```rust
use alloc::string::String;

fn tally(text: &str) -> [u32; 26] {
    let mut counts = [0u32; 26];
    for c in text.chars() {
        let c = c.to_ascii_lowercase();
        if 'a' <= c && c <= 'z' {
            let i = (c as u32 - 'a' as u32) as usize;
            counts[i] += 1;
        }
    }
    counts
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut text = String::new();
    stdin.read_to_string(&mut text)?;
    let counts = tally(text.as_str());
    for i in 0..counts.len() {
        let n = counts[i];
        if n > 0 {
            let letter = (b'a' + i as u8) as char;
            out.put(&f"{letter} ")?;
            for _ in 0..n {
                out.put("#")?;
            }
            out.line(&f" {n}")?;
        }
    }
    Ok(())
}
// stdin: Tea for two, and two for tea.
// expect: a ### 3
// expect: d # 1
// expect: e ## 2
// expect: f ## 2
// expect: n # 1
// expect: o #### 4
// expect: r ## 2
// expect: t #### 4
// expect: w ## 2
```

`text.as_str()` lends the `String` as the `&str` that `tally` takes.

## What this chapter used

- Arrays, `[T; N]`, `[v; n]` and `a[i]`:
  [programs and types](../../docs/reference.md#programs-and-types), in the reference.
- An index is proved in range; facts come from conditions and from a `for`'s range:
  [refinements and indexing](../../docs/reference.md#refinements-and-indexing).
- `with {}`, and effects a function doesn't write: [effects](../../docs/reference.md#effects).
- `String`, `&str`, `chars`, and reading standard input:
  [errors and libraries](../../docs/reference.md#errors-and-libraries).

## Exercises

1. Count the digits `0` to `9` too, in an array of their own, and print them after the letters.
2. Print one more line, saying how many characters were no letter at all. Can that count
   overflow? Ask the checker, with `with {}` on a function that does only that, and ask twice:
   with the count a `u32`, and a `usize`. Its answers differ, and its note says why.
3. Make every bar at most 40 `#`s long, the longest exactly 40 and the others in proportion, by
   a function that says `with {}`. The checker will ask what the division divides by, and
   whether the answer fits.
