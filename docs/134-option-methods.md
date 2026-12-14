# Step 134: `map_or`, `map_or_else`, `is_some_and` and `filter`

Code: `Option::map_or`, `map_or_else`, `is_some_and` and `filter` in
`core/option.t`.

Advent of Code's twelfth day kept the least distance found so far in an
`Option<u64>`, and wanted `best.map_or(d, |p| min(p, d))`: the least of
the two, or `d` where there's none yet. `Option` had no `map_or`, so it
compared `d` with itself, `min(best.unwrap_or(d), d)`. Rust's
`map_or_else`, `is_some_and` and `filter` were missing too. Now:

```rust
use core::cmp::min;

fn update(best: Option<u64>, d: u64) -> u64 { best.map_or(d, |p| min(p, d)) }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&update(Some(3), 5))?; // expect: 3
    out.line(&update(None, 5))?;    // expect: 5
    let none: Option<u8> = None;
    out.line(&none.map_or_else(|| 7, |x| x / 2))?;      // expect: 7
    out.line(&Some(4u8).is_some_and(|x| x > 3))?;       // expect: true
    out.line(&Some(2u8).filter(|x| *x > 3).is_none())?; // expect: true
    Ok(())
}
```

- **`o.map_or(default, f)`** is `f` of what's in `o`, or `default` where
  it's `None`.
- **`o.map_or_else(default, f)`** is the same, with `default` a closure
  called only where it's `None`.
- **`o.is_some_and(f)`** is whether `o` is a `Some` that `f` says yes to.
- **`o.filter(p)`** is `o` where it's a `Some` that `p` says yes to, and
  `None` otherwise; `p` is given a reference to what's in it.

Each takes `self`, as Rust's do: an `Option` that isn't `Copy` is used up
by the call, and `o.as_ref()` looks without taking.

## What each throws away

A method that would throw a value away asks for `Discard` of it, on the
method, as `unwrap_or` does (docs/06e-core.md), so an `Option` of
something linear has the rest:

- `map_or` throws `default` away on `Some`, so its `U` must be `Discard`.
  `map_or_else` makes its `U` only once, either way, so it needn't be.
- `is_some_and` gives what's in it to `f`, which may use it up, so its
  `T` needn't be `Discard`.
- `filter` throws away what `p` says no to, so it's only for an `Option`
  of what's `Discard`, in the impl that `unwrap_or` is in.
- Each throws its closures away uncalled on `None`, and `map_or_else`
  one of its two either way, so they must be `Discard`, as `map`'s is.

```rust,error
struct Fd { n: i64 }

fn close(fd: Fd) -> i64 {
    let Fd { n } = fd;
    n
}

fn main() {
    let none: Option<i64> = None;
    let _ = close(none.map_or(Fd { n: 7 }, |n| Fd { n }));
}
// error: `Option<T>::map_or` needs its `U` to implement `Discard`, and `Fd` doesn't
```

## What's known after

Where `is_some_and` says yes, the `Option` is known to be a `Some`, so
what's in it can be taken with `unwrap` in a function that can't panic:

```rust
fn larger(best: Option<u64>) -> u64 with {} {
    if best.is_some_and(|b| b > 3) { best.unwrap() } else { 0 }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&larger(Some(9)))?; // expect: 9
    out.line(&larger(None))?;    // expect: 0
    Ok(())
}
```

Its result says so, `{ r: bool | !r || self.is_some() }`, proved from
its body. `map_or` and `filter` say nothing in their types, and need not:
what step 55's free theorems know of a function generic in `U` or `T`
says it already. A `Some` that `filter` gives holds a `T`, which it could
only have been given in `o`, so `o.filter(p).is_some()` says `o` was a
`Some`; and `o.map_or(false, f)` is `true` only if it's what `f` gave,
which it could only have been called with what's in `o`. Through
`as_ref` too: `o.as_ref().is_some_and(f)` says `o` is a `Some`.

## Why it's sound

The methods are safe T in core, checked as any code is: their bodies are
`match`es, and `is_some_and`'s refinement is proved of its body where it's
checked in full. No rule of the checker changes, and a call of one is
checked as a call of `map` is: its closures' effects are its own,
`F::e`, and `map_or_else`'s are both, `{D::e, F::e}`.

## Tests

`tests/t/option_map_or.t` runs each method on a `Some` and a `None`,
t-aoc26's `update`, `map_or_else` and `is_some_and` of something linear,
and an `unwrap` after `is_some_and` in a function that says `with {}`,
which is refused without `is_some_and`'s refinement.
`err_option_map_or_linear` and `err_option_filter_linear` are what
throwing away something linear is refused as.

## What it doesn't do

- **`Result`'s `map_or`, `map_or_else`, `is_ok_and` and `is_err_and`**,
  each Rust's, and `Option::is_none_or`: once a program needs one.
- **The rest of Rust's `Option`:** `zip`, `xor`, `or`, `and`,
  `ok_or_else`, `get_or_insert_with`, `insert`, `inspect` and the like,
  each something a `match` says until a program needs it.

## Decisions

- **D1 (Claude's): `Discard` on each method, of what it throws away,**
  rather than on the impl, as `map` and `unwrap_or_else` ask it: so
  `map_or_else` and `is_some_and` are there for an `Option` of something
  linear, and `filter`, which can't be, is beside `unwrap_or`.
- **D2 (Claude's): a refinement on `is_some_and` alone.** It's the one
  whose `true` says what the `Option` was that nothing else knows: its
  `bool` isn't a type parameter, so no free theorem says where it came
  from. `filter`'s and `map_or`'s would say again what the free theorems
  do.
- **D3 (Claude's): `self`, as Rust's.** `is_some_and(&self, ..)` would
  keep an `Option` of something linear, but its `f` would get a
  reference, which isn't Rust's signature; `as_ref` gives that one.

## Exercises

1. Write `map_or` with `map` and `unwrap_or`. Which `Discard` bounds
   does yours need, and why are they the same as `map_or`'s?
2. Write `is_none_or(self, f)`, Rust's, true where `o` is `None` or `f`
   says yes. What can its result say of `self`?
3. Why can't `filter` be had for an `Option` of something linear? Write
   one that gives back what `p` says no to, and say what its result's
   type would be.

## Reading

- The Rust standard library's `Option`: `map_or`, `map_or_else`,
  `is_some_and` and `filter`, whose meanings these follow.
- Philip Wadler, *Theorems for free!* (1989), on what a function's type
  alone says it gives back; docs/55-free-theorems.md, what T makes of it.
