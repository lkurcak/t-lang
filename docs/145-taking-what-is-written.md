# Step 145: taking what's written

Code: `put` and `line` in `core/fmt.t`, `core/io.t` and `std/io.t`;
`String::of` in `alloc/string.t`; `panic_with` in `core/panic.t`;
`Stdin::read_to_string` in `std/io.t` and `ReadFile::read_to_string` in
`std/fs.t`; `Iterator::take` and `Take` in `core/iter.t`. The checker is as
it was: this is the library alone.

A program that reads some text and prints the start of it had more lines
about how than about what: a `String` made for `read_to_string` to fill, a
`&` before each format string, and a counter to stop by. None of the three
said anything a reader needed. Now it's

```rust
fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let text = os.stdin.read_to_string()?;
    for (i, line) in text.as_str().lines().enumerate().take(2) {
        os.stdout.line(f"{i}: {line}")?;
    }
    os.stdout.line(f"{text.len()} bytes")
}
// stdin: one
// stdin: two
// stdin: three
// expect: 0: one
// expect: 1: two
// expect: 14 bytes
```

## A value, or a reference to one

`line<unsized D: Display>(&mut self, x: &D)` wanted a reference, so what was
made only to be written, `f".."` most of all, was lent for no reason. It's
`line<D: Display + Discard>(&mut self, x: D)` now, and so are `put`,
`String::of` and `panic_with`. A `&T` is `Display` where `T` is
(docs/57-unsized-parameters.md), `&str` too, so every call that lent what it
wrote is still right, and means what it did.

What's given is moved, as anywhere:

```rust,error
use alloc::string::String;

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let name = String::from("ada");
    os.stdout.line(name)?;
    os.stdout.line(name)
}
// error: use of moved value `name`
```

`line(&name)` keeps it. What isn't `Discard` can't be given, as `line` would
have to throw it away, and can be lent, as before.

## Reading gives the text

`os.stdin.read_to_string()` and a `ReadFile`'s give a `String`, as
`os.fs.read_to_string(path)` always has. What put the text on the end of a
`String` there was is `alloc::io::read_to_string(&mut input, &mut text)`, for
any `Read`. `read_line` still fills the `String` it's lent, as a loop of it
uses one for every line.

## `take`

`it.take(n)` gives the first `n` values, or all if there are fewer, and never
asks `it` for one after them: reading a line that nobody wants could wait for
a key. Of a `BoundedIterator` it's one, whose `most` is the lesser of `n` and
`it.most()`, and of an `ExactSizeIterator` that's its `len`. Generic code
knows it by a law, as it does `rev`'s and `map`'s
(docs/88-iterator-laws.md):

```rust
fn two(xs: { xs: &[u8] | xs.len() > 5 }) -> { n: usize | n == 2 } with {} {
    let mut n = 0usize;
    for _ in it: xs.iter().take(2) invariant n + it.len() == 2 {
        n = n + 1;
    }
    n
}

fn main() {
    assert_eq(&two(b"abcdef"), &2);
}
```

## What it doesn't do

- **`rev` of a `take`.** `Take` isn't a `DoubleEndedIterator`: its last value
  is `n` from the front, so it would throw away what's behind it first.
- **`take_while`,** which no program has asked for.
- **`assert_eq(a, b)`.** It lends both sides still, as `==` does.
- **A stream written through a `&`,** so that `os` needn't be `mut`. That
  writes happen in the order the types see (lemma C2 of docs/19-std-io.md)
  rests on the `&mut`.

## Decisions

- **D1 (owner's, 28 Dec 2026): `put` and `line` take a value.** The price is
  that `line(name)` uses `name` up. The error says so, and a `&` mends it.
- **D2 (owner's, 28 Dec 2026): `read_to_string` gives the text back,** which
  breaks what called it with a `String` to fill.
- **D3 (owner's, 28 Dec 2026): there's a `take`.**
- **D4 (Claude's): `String::of` and `panic_with` go with `line`,** as they take
  the same things, and one that wanted a `&` where the others don't would have
  to be remembered.

## Exercises

1. `line(&name)` and `line(name)` print the same. When is each what you want?
2. Write `take` as a function of a `for` and a `break`. What does the caller
   have to say that `take(n)` says for them?
3. Why does `skip` need its values to be `Discard`, and `take` not?

## Reading

- Rust's `Iterator::take`, and `std::io::read_to_string`, a function that
  gives back a `String` beside `Read`'s method that fills one.
