# Step 146: `&text` as a `&str`

Code: `lends_as`, `Checker::coerce`, `points_to_held` and `lending_method`
in `src/check/expr.rs`; `Builder::unsize` in `src/borrowck/build.rs`;
`meant_value` in `src/check/meant.rs`. The libraries are as they were.

Since step 73 a `&[T; N]` is a `&[T]` where one is wanted, and a `&List<T>`
wasn't, nor a `&String` a `&str`: `tally(text.as_str())`. Steps 22 and 143
gave as the reason that T has no implicit coercions, but it had: a `&mut T`
as a `&T` and a `&Box<T>` as a `&T` since step 5, and the array's. What was
left was a rule for two types, that nothing explained, and that nine of T's
repos wrote `.as_str()` 208 times for. Now a `&` is enough:

```rust
use alloc::list::List;
use alloc::string::String;

fn words(text: &str) -> usize { text.split_whitespace().count() }

fn zero(xs: &mut [i64]) {
    for x in xs {
        *x = 0;
    }
}

fn main(mut os: std::Os) -> Result<(), std::io::Error> {
    let text = String::from("to be or not");
    os.stdout.line(words(&text))?; // expect: 4
    let mut l: List<i64> = List::from_slice(&[1, 2]);
    zero(&mut l);
    os.stdout.line(l.as_slice() == [0, 0].as_slice()) // expect: true
}
```

## The rule

A reference to what holds a value can be used as a reference to what it
holds, where that's wanted, for these and nothing else:

| Given | Used as | By |
|---|---|---|
| `&&T`, `&Box<T>` | `&T` | `**` |
| `&[T; N]`, `&mut [T; N]` | `&[T]`, `&mut [T]` | `as_slice`, `as_mut_slice` |
| `&List<T>`, `&mut List<T>` | `&[T]`, `&mut [T]` | `as_slice`, `as_mut_slice` |
| `&String` | `&str` | `as_str` |

The `&` is always written, or there already, as of an `s: &String`: so what's
lent looks lent, and what's moved, moved. `words(text)` is refused, and the
error says to write `&text`.

> **Lemma L1 (it's a call).** A `&String` used as a `&str` is `as_str()` of
> it, at the same place, and a `&List<T>` used as a `&[T]` is `as_slice()`:
> the borrow checker, the refinement checker and the backends see that call,
> as lemma C1 of [step 73](73-for-over-collections.md) has it of an array.

*Proof.* `coerce` records the method, by its symbol, found as the array's is,
and `Builder::unsize` lowers it to the MIR of the call. Nothing later knows
that it wasn't written. ∎

So it's as safe as what a program could write before, and each thing a
program knew of `s.as_str()` it knows of `&s`: that it's as long as `s`, that
`s` can't be pushed to while it's read, that nothing's written through it that
the list's type doesn't allow. It can't allocate, fail or panic:

```rust,error
use alloc::string::String;

fn id(s: &str) -> &str { s }

fn main() with alloc {
    let mut s = String::from("a");
    let r = id(&s);
    s.push_str("bcdefgh");
    assert_eq(r, "a");
}
// error: cannot borrow `s` as mutable while `s` is borrowed
```

A `&&str` given by a `&` where a `&str` is wanted, `count(&name)` of a
`name: &str`, was refused though the reference said it wasn't, as a `str` is
only ever behind a reference and that was asked first. It's taken now, as is
a `&` of a `Box` of an array.

## What it doesn't do

- **Guess.** It's used as another only where the type that's wanted is known.
  `assert_eq(&s, "a")` wants two of one type, and `s` said which: it's
  `assert_eq(s.as_str(), "a")` still. Nor is it done inside another type, as
  of `Some(&s)` where an `Option<&str>` is wanted.
- **Find methods.** `text.trim()` is `text.as_str().trim()` still. A method
  that `String` got later could change what such a call means, and nothing
  would say so.
- **Match, or compare from the left.** `match s.as_str() { "a" => .. }`, and
  `s.as_str() == "a"`: neither says a type that's wanted of `s`.
- **Types of a program's own.** There's no `Deref`. A `Matrix` that has an
  `as_slice` is asked for it by name.

## Decisions

- **D1 (owner's, 28 Dec 2026): `&s` stands in for `s.as_str()`,** and `&l` for
  `l.as_slice()`. It takes back "T has no implicit coercions" (steps 22 and
  143), which step 73 had for arrays.
- **D2 (Claude's): these types alone.** A trait would let any library add to
  what a `&` may mean, so nobody could know it from the reference. The checker
  names `String` and `List`, as its messages did.
- **D3 (Claude's): `as_str` and `as_slice` stay,** for where no type is wanted.

## Exercises

1. `fn f<T>(xs: &[T])` takes a `&List<u8>`, and `fn g<T>(x: &T)` takes it too.
   What is `T` in each?
2. Why must a `&mut List<{ i: usize | i < 3 }>` not be used as a
   `&mut [usize]`? Which test tries it?
3. Let `text.trim()` find `str`'s methods. Write a program that means one thing
   today and another once `String` has a `trim` of its own.

## Reading

- The Rust reference, *Type coercions*, and the chapter of the Rust book on
  `Deref`, whose trait is what D2 leaves out.
