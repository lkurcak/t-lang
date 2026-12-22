# 4. A calculator

This chapter's program reads sums, a line at a time, and prints what each comes to, or what's
wrong with it. Given these, in `sums.txt`:

```text,file=sums.txt
2 * (3 + 4)
1 + 2 * 3 - 4
-(2 + 3) * -2
7 / 2
1 / (2 - 2)
2 * (3 + 4
3 $ 4
9223372036854775807 + 1
```

it prints:

```text,finished
$ t calc.t < sums.txt
2 * (3 + 4) = 14
1 + 2 * 3 - 4 = 3
-(2 + 3) * -2 = 10
7 / 2 = 3
1 / (2 - 2): division by zero
2 * (3 + 4: the line ends too soon
3 $ 4: unexpected `$`
9223372036854775807 + 1: too big
```

The programs so far could stop when something didn't fit, and say so, and that was good enough
for them. A calculator can't. What it reads is whatever somebody typed, and a line that's wrong
should cost its writer one line of complaint, and leave the calculator waiting for the next. So
this chapter is about the other way to fail, where what went wrong is a value that's handed
back. And once every failure is a value, the function that works a line out can say `with {}`:
no line that anybody can type stops it.

## A number, first try

The smallest thing in a sum is a number, so that's the first function: it reads a number from
the front of a text, and gives it back with the text that's left.

```rust,file=calc.t,part=use
use alloc::string::String;
```

```rust,file=calc.t,part=number
/// The number at the start of `s`, and the text after it.
fn number(s: &str) -> (i64, &str) {
    let mut value: i64 = 0;
    let mut rest = s;
    let mut digits = s.chars();
    while let Some(c) = digits.next() {
        let Some(digit) = c.to_digit(10) else { break };
        value = value * 10 + digit as i64;
        rest = digits.as_str();
    }
    (value, rest)
}
```

```rust,file=calc.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut line = String::new();
    while stdin.read_line(&mut line)? {
        let (value, _) = number(line.as_str());
        out.line(&f"{line} = {value}")?;
    }
    Ok(())
}
```

`number` gives back two things, as a pair: `(i64, &str)` is the type of a number and a string
together, `(value, rest)` makes one, and `let (value, _) = ..` takes one apart.

`s.chars()` is the iterator that a `for` would go through. Here the function keeps it, in
`digits`, and asks it for each character itself, because it wants something more from it:
`digits.as_str()` is the text the iterator hasn't given yet. `c.to_digit(10)` is the digit that
`c` is in base ten, as a `Some`, or `None` if it isn't one. `let Some(digit) = .. else { break };`
names what's in the `Some`, and where there's none, runs the `else`, which has to leave: here,
the loop.

In `main`, `read_line` puts the next line of input in `line`, without its line break, and gives
`true`, or `false` when the input has ended.

Four lines to try it on, in `first.txt`, and what it makes of them:

```text,file=first.txt
42
x
99999999999999999999
7
```

```text
$ t calc.t < first.txt
42 = 42
x = 0
runtime error: integer overflow
  --> calc.t:10:17
   |
10 |         value = value * 10 + digit as i64;
   |                 ^^^^^^^^^^
```

Two things are wrong, and they're the two that this chapter is about.

`x = 0` is the quiet one. `number` found no digits and gave back the 0 it started with. C's
`atoi` does exactly that, and it's the oldest way there is to report a failure: a value that
means "it didn't work" by agreement. It needs a value to spare, and here there's none, as 0 is
a number like any other. Whoever gets a 0 from `number` can't tell which it was.

The third line is the loud one. Twenty nines are no `i64`, the multiplication stopped the
program, as chapter 1's did, and the fourth line was never read. For a table of powers, stopping
was honest. For a calculator it means one slip of the finger loses the session.

## Errors as values

What can be wrong with a line is a short list, and T has a kind of type for a short list. An
*enum* is one of several named things, its *variants*:

```rust,file=calc.t,part=use
use alloc::string::String;
use core::fmt::{Display, Write};
```

```rust,file=calc.t,part=error
/// What's wrong with a line.
#[derive(Discard)]
enum Error {
    /// A character that can't be where it is.
    Unexpected(char),
    /// The line ended where there was more to come.
    End,
    /// A number that's no `i64`, written or worked out.
    TooBig,
    /// A division by zero.
    DivisionByZero,
    /// More parentheses inside each other than `DEEPEST`.
    TooDeep,
}

impl Display for Error {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        match self {
            Error::Unexpected(c) => w.put(&f"unexpected `{c}`"),
            Error::End => w.put("the line ends too soon"),
            Error::TooBig => w.put("too big"),
            Error::DivisionByZero => w.put("division by zero"),
            Error::TooDeep => w.put("too many parentheses"),
        }
    }
}
```

A value of type `Error` is one of the five, and `Unexpected` carries a value of its own, the
character. They're written with the enum's name, `Error::End`, `Error::Unexpected('$')`, and a
`match` tells them apart.

`Option` is an enum too, with the variants `None` and `Some(v)`, and so is `Result`: a
`Result<T, E>` is `Ok(v)`, with a `T`, or `Err(e)`, with an `E`. It's an `Option` whose "nothing"
comes with a reason. That's what a function that may fail gives back, and its type says both
what it gives when it works and what it gives when it doesn't.

`#[derive(Discard)]` lets an `Error` be dropped when nobody wants it any more. A type has to say
that, and chapter 9 is about the types that don't.

The `impl Display for Error` says how an `Error` is written, wherever a text is made with one:
`{e}` in a format string writes `e` by its `fmt`. Its first line is the same for every type, and
chapter 8 reads it word for word; what matters here is the `match`, an arm for each variant,
each writing its words to `w`.

With that, `number` can say what went wrong:

```rust,file=calc.t,part=found
/// What's at the start of `s`, where something else should be.
fn found(s: &str) -> Error with {} {
    match s.chars().next() {
        Some(c) => Error::Unexpected(c),
        None => Error::End,
    }
}
```

```rust,file=calc.t,part=number
/// The number at the start of `s`, and the text after it.
fn number(s: &str) -> Result<(i64, &str), Error> with {} {
    let mut value: i64 = 0;
    let mut rest = s;
    let mut digits = s.chars();
    while let Some(c) = digits.next() {
        let Some(digit) = c.to_digit(10) else { break };
        let tens = checked_mul(value, 10).ok_or(Error::TooBig)?;
        value = checked_add(tens, digit as i64).ok_or(Error::TooBig)?;
        rest = digits.as_str();
    }
    if rest.len() < s.len() { Ok((value, rest)) } else { Err(found(s)) }
}
```

The quiet failure first. If nothing was read, `rest` is as long as `s` was, and `number` gives
back an `Err`, with what it found in place of a digit. Otherwise it's `Ok`, with the pair. No
number is set aside to mean failure, and nobody can take an `Err` for one: the caller has a
`Result`, and has to take it apart to get at the number.

Then the loud one. `checked_mul(a, b)` multiplies as `*` does, but where `*` would stop the
program it gives `None`: its result is an `Option<i64>`. (It needs no `use`. Like `Option`
itself, it's there in every program, and so are `checked_add`, `checked_sub` and
`checked_div`.) `ok_or(Error::TooBig)` makes a `Result`
of that, `Ok(v)` from `Some(v)`, and `Err(Error::TooBig)` from `None`.

And then `?`, which has been at the end of every `line` since chapter 1. Here's all of what it
does. After a `Result`, `?` gives what's in the `Ok` and the function goes on; but if it's an
`Err`, the function returns right there, with that `Err` as its own result. So the two lines
with `?` read as arithmetic, `tens` is `value` times ten, and the case where it isn't is in the
`?`. The function's own result has to be a `Result` with the same type of error, which is why
`main`, where every `?` so far has been, gives back a `Result<(), std::io::Error>`.

`number` now says `with {}`, and the checker has no complaint. The arithmetic that's left,
`digit as i64`, can't go wrong, as a digit is below ten. Everything else that could has become a
value.

## Sums, products and parentheses

A sum is products with `+` and `-` between them. A product is smaller things with `*` and `/`
between them, which is what makes `1 + 2 * 3` come to 7 and not 9. And the smaller things, call
them atoms, are numbers, or `-` and an atom, or a whole sum in parentheses. That's a function
each, and each has `number`'s shape: read what you can from the front, and give it back with
the rest.

```rust,file=calc.t,part=atom
/// How deep parentheses can go.
const DEEPEST: u32 = 100;

/// A number, a `-` and what it negates, or a sum in parentheses.
fn atom(s: &str, depth: u32) -> Result<(i64, &str), Error> with {} {
    if depth >= DEEPEST {
        return Err(Error::TooDeep);
    }
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('-') {
        let (value, rest) = atom(rest, depth + 1)?;
        Ok((checked_neg(value).ok_or(Error::TooBig)?, rest))
    } else if let Some(rest) = s.strip_prefix('(') {
        let (value, rest) = sum(rest, depth + 1)?;
        match rest.strip_prefix(')') {
            Some(rest) => Ok((value, rest)),
            None => Err(found(rest)),
        }
    } else {
        number(s)
    }
}
```

`trim_start` is `s` without the spaces at its front. `s.strip_prefix('-')` is what follows a `-`
at the front of `s`, as a `Some`, or `None` if `s` starts with something else; and `if let` is
`while let` done once: its block runs if the pattern matches, and the `else` if it doesn't.
`return` leaves the function with a result, from anywhere in it. A `const` is a value with a
name, fixed when the program is compiled.

An atom in parentheses holds a sum, which is made of products, which are made of atoms: the
three functions call each other, which they may, in whatever order they're written. `depth`
counts how far in they are. It's a few lines on.

```rust,file=calc.t,part=divide
/// `a / b`, if there's such a number.
fn divide(a: i64, b: i64) -> Result<i64, Error> with {} {
    if b == 0 {
        return Err(Error::DivisionByZero);
    }
    Ok(a / b)
}
```

```rust,file=calc.t,part=product
/// Atoms with `*` and `/` between them.
fn product(s: &str, depth: u32) -> Result<(i64, &str), Error> with {} {
    let (mut value, mut rest) = atom(s, depth)?;
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('*') {
            let (by, after) = atom(after, depth)?;
            value = checked_mul(value, by).ok_or(Error::TooBig)?;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('/') {
            let (by, after) = atom(after, depth)?;
            value = divide(value, by)?;
            rest = after;
        } else {
            return Ok((value, rest));
        }
    }
}
```

```rust,file=calc.t,part=sum
/// Products with `+` and `-` between them.
fn sum(s: &str, depth: u32) -> Result<(i64, &str), Error> with {} {
    let (mut value, mut rest) = product(s, depth)?;
    loop {
        if let Some(after) = rest.strip_prefix('+') {
            let (more, after) = product(after, depth)?;
            value = checked_add(value, more).ok_or(Error::TooBig)?;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('-') {
            let (less, after) = product(after, depth)?;
            value = checked_sub(value, less).ok_or(Error::TooBig)?;
            rest = after;
        } else {
            return Ok((value, rest));
        }
    }
}
```

`loop` goes round until something leaves it. A product is an atom, and then for as long as a `*`
or a `/` follows, another atom, multiplied in or divided by. `sum` is the same with `+` and `-`,
over products. (It trims nothing itself: what `product` gives back starts at something that
isn't a space.) Every `?` in them is a place where a line can turn out to be wrong, and what's
wrong goes straight up to whoever asked.

That's `eval`, which wants a sum and then nothing more, and `main`, where an error stops going
up. `main` takes the `Result` apart, and either way writes a line and goes on to the next:

```rust,file=calc.t,part=eval
/// What a line comes to.
fn eval(line: &str) -> Result<i64, Error> with {} {
    let (value, rest) = sum(line, 0)?;
    if rest.is_empty() { Ok(value) } else { Err(found(rest)) }
}
```

```rust,file=calc.t,part=main
fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut line = String::new();
    while stdin.read_line(&mut line)? {
        match eval(line.as_str()) {
            Ok(value) => out.line(&f"{line} = {value}")?,
            Err(e) => out.line(&f"{line}: {e}")?,
        }
    }
    Ok(())
}
```

Two kinds of error meet in `main`, and it treats them differently, as it should. A line that's
wrong is the calculator's business: it's reported, and the loop goes on. An output that can't be
written is not: `?` hands that to whoever ran the program.

## What the checker knew

Every function from `number` to `eval` says `with {}`, and one of them is mistaken:

```text
$ t calc.t < sums.txt
type error: `/` may panic, but `divide` doesn't say `with panic`
  --> calc.t:81:8
   |
81 |     Ok(a / b)
   |        ^^^^^
   = help: say `with panic`
   = help: or drop the `with`: it isn't exported, so it can have its body's effects
   = note: required condition: b != 0 && !(a == -9223372036854775808 && b == -1)
   = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
   = note: known here: b != 0; -9223372036854775808 <= a; a <= 9223372036854775807; -9223372036854775808 <= b; b <= 9223372036854775807
```

`divide` tested for zero, and the checker saw it: `b != 0` is the first thing under `known
here`. It's the second half of the condition that it can't show. There's one more division of
`i64`s that has no answer: the least of them, -9223372036854775808, divided by -1. That would be
9223372036854775808, which is one more than the greatest `i64`.

Everybody remembers zero. In C the other division is undefined, and on the commonest processors
it ends the program, as dividing by zero does. A calculator in C that tested for zero would have
one line left that kills it, and it could go unfound for years. Here it's found before the
calculator has worked out its first sum, by asking for `with {}` and reading what comes back.

`checked_div` is `None` for both, so the cure is the one that the other operators have:

```rust,file=calc.t,part=divide
/// `a / b`, if there's such a number.
fn divide(a: i64, b: i64) -> Result<i64, Error> with {} {
    if b == 0 {
        return Err(Error::DivisionByZero);
    }
    checked_div(a, b).ok_or(Error::TooBig)
}
```

The test for zero stays, though the program would check without it. It's there for the person
at the keyboard, who should be told which of the two it was.

## What `with {}` promises, and what it doesn't

`eval` says `with {}`, and so does everything it calls. A function that calls only such
functions, and does nothing risky itself, keeps the promise, and that's how the checker checked
it: each function against its own body, taking the others at their word. So the claim at the
top of the chapter isn't a hope. No line stops `eval` by a panic, however long or strange, and
that includes the lines nobody has thought of.

`with {}` rules out one more thing: asking the system for memory, which is the effect `alloc`.
`eval` builds nothing. The line is lent to it, and what it hands around are numbers and
references into that line.

Two things `with {}` doesn't promise, and a careful program looks after them itself.

It doesn't promise that a function ends. `product`'s loop ends because each time round reads
some of the line, and the line is finite, but that's our argument. The checker didn't make it,
and wouldn't have missed it.

And it doesn't promise the stack. Each `(` is an `atom` calling `sum` calling `product` calling
`atom`, and every call takes a little memory that it gives back as it returns. A line of a
hundred thousand `(` would use that memory up, and the system would end the program, whatever
its types say. That's what `depth` is for. `atom` is handed how deep it is, hands on one more,
and past `DEEPEST` gives back an error like any other. (The `depth + 1` can't overflow, and the
checker knows why: `atom` has just returned if `depth` wasn't below 100.) So the claim holds
of the whole program, but part of it is the program's own doing.

## The whole program

```rust,file=calc.t
use alloc::string::String;
use core::fmt::{Display, Write};

/// What's wrong with a line.
#[derive(Discard)]
enum Error {
    /// A character that can't be where it is.
    Unexpected(char),
    /// The line ended where there was more to come.
    End,
    /// A number that's no `i64`, written or worked out.
    TooBig,
    /// A division by zero.
    DivisionByZero,
    /// More parentheses inside each other than `DEEPEST`.
    TooDeep,
}

impl Display for Error {
    fn fmt<W: Write>(&self, w: &mut W) -> Result<(), W::Error> with W::e {
        match self {
            Error::Unexpected(c) => w.put(&f"unexpected `{c}`"),
            Error::End => w.put("the line ends too soon"),
            Error::TooBig => w.put("too big"),
            Error::DivisionByZero => w.put("division by zero"),
            Error::TooDeep => w.put("too many parentheses"),
        }
    }
}

/// What's at the start of `s`, where something else should be.
fn found(s: &str) -> Error with {} {
    match s.chars().next() {
        Some(c) => Error::Unexpected(c),
        None => Error::End,
    }
}

/// The number at the start of `s`, and the text after it.
fn number(s: &str) -> Result<(i64, &str), Error> with {} {
    let mut value: i64 = 0;
    let mut rest = s;
    let mut digits = s.chars();
    while let Some(c) = digits.next() {
        let Some(digit) = c.to_digit(10) else { break };
        let tens = checked_mul(value, 10).ok_or(Error::TooBig)?;
        value = checked_add(tens, digit as i64).ok_or(Error::TooBig)?;
        rest = digits.as_str();
    }
    if rest.len() < s.len() { Ok((value, rest)) } else { Err(found(s)) }
}

/// How deep parentheses can go.
const DEEPEST: u32 = 100;

/// A number, a `-` and what it negates, or a sum in parentheses.
fn atom(s: &str, depth: u32) -> Result<(i64, &str), Error> with {} {
    if depth >= DEEPEST {
        return Err(Error::TooDeep);
    }
    let s = s.trim_start();
    if let Some(rest) = s.strip_prefix('-') {
        let (value, rest) = atom(rest, depth + 1)?;
        Ok((checked_neg(value).ok_or(Error::TooBig)?, rest))
    } else if let Some(rest) = s.strip_prefix('(') {
        let (value, rest) = sum(rest, depth + 1)?;
        match rest.strip_prefix(')') {
            Some(rest) => Ok((value, rest)),
            None => Err(found(rest)),
        }
    } else {
        number(s)
    }
}

/// `a / b`, if there's such a number.
fn divide(a: i64, b: i64) -> Result<i64, Error> with {} {
    if b == 0 {
        return Err(Error::DivisionByZero);
    }
    checked_div(a, b).ok_or(Error::TooBig)
}

/// Atoms with `*` and `/` between them.
fn product(s: &str, depth: u32) -> Result<(i64, &str), Error> with {} {
    let (mut value, mut rest) = atom(s, depth)?;
    loop {
        rest = rest.trim_start();
        if let Some(after) = rest.strip_prefix('*') {
            let (by, after) = atom(after, depth)?;
            value = checked_mul(value, by).ok_or(Error::TooBig)?;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('/') {
            let (by, after) = atom(after, depth)?;
            value = divide(value, by)?;
            rest = after;
        } else {
            return Ok((value, rest));
        }
    }
}

/// Products with `+` and `-` between them.
fn sum(s: &str, depth: u32) -> Result<(i64, &str), Error> with {} {
    let (mut value, mut rest) = product(s, depth)?;
    loop {
        if let Some(after) = rest.strip_prefix('+') {
            let (more, after) = product(after, depth)?;
            value = checked_add(value, more).ok_or(Error::TooBig)?;
            rest = after;
        } else if let Some(after) = rest.strip_prefix('-') {
            let (less, after) = product(after, depth)?;
            value = checked_sub(value, less).ok_or(Error::TooBig)?;
            rest = after;
        } else {
            return Ok((value, rest));
        }
    }
}

/// What a line comes to.
fn eval(line: &str) -> Result<i64, Error> with {} {
    let (value, rest) = sum(line, 0)?;
    if rest.is_empty() { Ok(value) } else { Err(found(rest)) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut stdin = os.stdin;
    let mut out = os.stdout;
    let mut line = String::new();
    while stdin.read_line(&mut line)? {
        match eval(line.as_str()) {
            Ok(value) => out.line(&f"{line} = {value}")?,
            Err(e) => out.line(&f"{line}: {e}")?,
        }
    }
    Ok(())
}
```

Run with no file, `t calc.t` reads what's typed, and answers each line as it's entered.

## What this chapter used

- Enums, their variants, and `match`, `if let` and `let .. else`:
  [programs and types](../docs/reference.md#programs-and-types), in the reference.
- `Result`, `?`, and a `main` that gives one back:
  [errors and libraries](../docs/reference.md#errors-and-libraries).
- `checked_add` and the others, in every program without a `use`:
  [`core/num.t`](../core/num.t).
- `Display`, and what a format string asks of its holes: [formatting](../docs/18-fmt.md).
- `alloc`, and what `with {}` leaves out: [effects](../docs/reference.md#effects).

## Exercises

1. Add `%`, the remainder, beside `*` and `/`. Ask the checker which divisions have no remainder.
2. Take the test for zero out of `divide`. The program still checks. What does it now say of
   `1 / 0`, and why was the test there?
3. `-9223372036854775808` is an `i64`, and the calculator says it's too big. Why? What's the
   least number it will read, and what's the least it can work out?
4. Say where a line is wrong: under the line, print a `^` below the character that the error
   is about. `found` knows how much of the line was left, and `eval` how long it was.
5. Add `^`, to the power of: `2 ^ 10` is 1024. It binds tighter than `*`, and `2 ^ 3 ^ 2` is 2
   to the 9th. Which of chapter 1's functions is it, and what must it do that chapter 1's didn't?
