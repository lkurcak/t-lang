[← T's book: which shape?](../book-approach.md)

*A sample of "A promise a chapter": its chapter 3, whole. Chapter 1 was what a function's type
says, and leaves out; chapter 2 was `with`, what a call may do, and ended on a function that
couldn't say `with {}`.*

# 3. `{ x: T | p }`: what must be true

Chapter 2 ended here:

```rust,error
fn letter(i: u8) -> char with {} { (b'a' + i) as char }
// error: `+` may panic, but `letter` doesn't say `with panic`
```

`letter(3)` is `d`. `letter(200)` isn't anything: `b'a'` is 97, and 297 is no `u8`. The type says
the function takes any `u8`, and for most of them it has no answer. Chapter 2's way to be honest
about that was `with panic`. This chapter's is to say which `u8`s it takes.

## A type with a condition

```rust
fn letter(i: { i: u8 | i < 26 }) -> char with {} { (b'a' + i) as char }
```

`{ i: u8 | i < 26 }` reads "an `i` that's a `u8`, such that `i < 26`". It's a *refinement* of
`u8`: the same values, fewer of them. The name before the colon is only for the condition to
use, and needn't be the parameter's.

In the body, the condition is known. `i` is below 26, so `b'a' + i` is at most 122, which is a
`u8`: the `+` that was refused is proved, and `with {}` stands. The function has the same body
as before. What changed is what it's a function of.

## Whoever calls it

A condition on a parameter is a question to every caller, asked where the call is.

```rust,error
fn letter(i: { i: u8 | i < 26 }) -> char with {} { (b'a' + i) as char }

fn show(n: u8) -> char with {} { letter(n) }
// error: can't prove `i < 26` for argument `i` of `letter`
```

```text
type error: can't prove `i < 26` for argument `i` of `letter`
 --> letter.t:3:41
  |
3 | fn show(n: u8) -> char with {} { letter(n) }
  |                                         ^
  = note: required condition: n <= 25
  = note: the current proof procedure could not establish this condition from the available facts; this does not show that it is false
  = note: known here: 0 <= n; n <= 255
```

The danger didn't go away when `letter` got its condition. It moved, from inside `letter`, where
nothing could be done about it, to the one place that knows where `n` comes from. And `show`
has the choices `letter` had, and some `letter` didn't:

```rust
fn letter(i: { i: u8 | i < 26 }) -> char with {} { (b'a' + i) as char }

fn show(n: u8) -> char with {} {
    if n < 26 { letter(n) } else { '?' }
}

fn wrap(n: u8) -> char with {} { letter(n % 26) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&letter(3))?; // expect: d
    out.line(&show(200))?; // expect: ?
    out.line(&wrap(200))?; // expect: s
    Ok(())
}
```

`letter(3)` needs nothing said: 3 is below 26. `show` tests, and inside the `if` its condition
is known. `wrap` computes, and the checker knows a remainder by 26 is below 26. A fourth way is
to pass the question on: give `show` a parameter of type `{ n: u8 | n < 26 }`, and its callers
answer.

None of this is decided while the program runs. Each call above was shown to keep `letter`'s
condition when the program was checked, and a call that can't be shown to isn't compiled. There
is no way to say "trust me" instead.

## What comes back

A result can have a condition too, and then everything turns around: the function proves it,
and its callers know it.

```rust
fn slot(c: char) -> Option<{ i: u8 | i < 26 }> with {} {
    if 'a' <= c && c <= 'z' { Some((c as u32 - 'a' as u32) as u8) } else { None }
}
```

`slot` gives a letter's place in the alphabet, and `None` for anything else. The refinement is
inside the `Option`: whatever is in a `Some` it returns is below 26. The checker proves that
where the `Some` is made. There `c` is between `a` and `z`, 97 and 122 as numbers, so the
difference is between 0 and 25. Change `'z'` to `'{'`, the character after it, and the function
is refused, for its own result:

```text
type error: can't prove `i < 26` for the result of `slot`
```

Now the two meet. ROT13 is the cipher that moves each letter thirteen places along, and round to
the start again past `z`:

```rust
use alloc::string::String;

fn letter(i: { i: u8 | i < 26 }) -> char with {} { (b'a' + i) as char }

fn slot(c: char) -> Option<{ i: u8 | i < 26 }> with {} {
    if 'a' <= c && c <= 'z' { Some((c as u32 - 'a' as u32) as u8) } else { None }
}

fn rot13(c: char) -> char with {} {
    match slot(c) {
        Some(i) => letter((i + 13) % 26),
        None => c,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let secret: String = "tea for two".chars().map(rot13).collect();
    out.line(&secret)?; // expect: grn sbe gjb
    let plain: String = secret.as_str().chars().map(rot13).collect();
    out.line(&plain)?; // expect: tea for two
    Ok(())
}
```

`rot13` has no test in it, and it says `with {}`. `i + 13` fits a `u8` because `slot` said `i`
is below 26. The remainder is below 26, which is what `letter` asks. And `rot13` was checked
without looking inside either of them: all it used was their first lines. If `slot`'s body is
rewritten tomorrow and still keeps its promise, `rot13` still checks, unread.

## Who proves, who knows

| The condition is on | It's proved by | It's known in |
|---|---|---|
| a parameter | each caller, at the call | the function's body |
| a result | the function's body, where it returns | each caller, after the call |

That table is the whole method. The checker never follows a call into the function it calls. It
checks each function once, against the signatures of what it calls, and a signature that says
enough makes that sufficient. It's why a refusal is always about one line and one signature.
And it's why a condition is part of what a function *is*: add one to a parameter, and callers
that checked yesterday may be refused today, each at the place that has to change.

A refined value is still a value of its type. An `{ i: u8 | i < 26 }` goes anywhere a `u8` goes,
and only loses what was known of it.

## A name for it

A condition written three times wants a name:

```rust
type Slot = { i: u8 | i < 26 };

fn letter(i: Slot) -> char with {} { (b'a' + i) as char }

fn slot(c: char) -> Option<Slot> with {} {
    if 'a' <= c && c <= 'z' { Some((c as u32 - 'a' as u32) as u8) } else { None }
}
```

The alias means the refinement written out, no more: a `Slot` is not a new type, and any `u8`
shown to be below 26 is one.

## What a condition can say

A condition is about integers and `bool`s: comparisons, `&&`, `||` and `!`, sums and
differences, products of two unknowns, and `/` and `%` by a constant. It can name the
parameters before it, and a result's can name them all:

```rust
fn clamp(lo: i64, hi: { h: i64 | h >= lo }, x: i64) -> { r: i64 | lo <= r && r <= hi } with {} {
    if x < lo { lo } else if x > hi { hi } else { x }
}
```

It can't say "for every", and it can't talk about floats. And the checker's search for a proof
is bounded: what it proves is true, and some true things it doesn't prove, which is what every
refusal's middle note is saying. Chapter 4 walks out to that edge on purpose: if a result's
condition is a thing proved, then a function is a proof, and T can be asked for a little
mathematics.
