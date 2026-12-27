[← Backlog](../BACKLOG.md)

# A closure over a value of an `impl` type can't be built

Found by the review of T of 27 Dec 2026, on 0.152.4. This checks, and `t run --interp` prints 2:

```rust
fn halver() -> impl Fn(i64) -> i64 + Discard { |x: i64| x / 2 }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let h = halver();
    let twice = move |x: i64| h(h(x));
    out.line(&twice(8))
}
```

`t run` and `t build` stop with a backtrace, "no C type for `impl core::ops::Fn(i64) -> i64 + ..`",
`src/cgen.rs:580`. So do 0.60.0 and each release tried since. Of
`(0..3i64).map(|_n| halver()).map(|h| h(8))` the interpreter stops too: "effect `<impl .. as
core::ops::FnOnce>::e` left after monomorphising".

## Why

A copy of a function has each `impl` type replaced by the one it stands for (`Cx::subst`, `src/mono.rs`).

- What a closure captured isn't read through that, in any of the four places that ask it: a struct's
  fields are resolved (`field_types`), and a closure's come as they were checked (`fields_at`).
- `reveal` (`src/traits.rs`) replaces the `impl` types and then works out the projections, and what one
  of those is may name an `impl` type again: the effects of `|h| h(8)` are those of `h`.

No program of `tests/t` has a closure capture such a value.

## What was tried

[The patch](closures-over-impl/captures.patch), a dozen lines, does both. Five functions that give an
`impl Fn`, `FnOnce` or `Iterator`, one that owns a list among them, each used in 13 ways by closures,
make 65 programs, of which 60 check. 0.152.4 built none of them. With the patch all 60 give the right
answer, interpreted and compiled, and gcc's AddressSanitizer has nothing to say. Its test fails without
it.

`reveal` now goes round again, so its comment's "It ends" wants another line: a projection it worked out
is gone, and no hidden type holds its own `impl` type. That was argued, not tried.

It changes what `t` builds, so it's a release.
