[← Backlog](../BACKLOG.md)

# A closure given one written after it stops `t`

Found fixing 0.145.1, and there on every release tried. This checks and prints 42 with the
lines of `id` and `keep` the other way round:

```rust
use alloc::boxed::Box;

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let s = Box::new(41u64);
    let id = |k| k;
    let keep = || *s + 1;
    let same = id(keep);
    out.line(&same())?;
    Ok(())
}
```

As written, `t check` ends with

```text
internal error: entered unreachable code: `{closure}: core::mem::Copy` asked before the
closure's captures were known
```

from `traits::implements_at` (`src/traits.rs`), asked by `Checker::uses_in`, under
`settle_closures`. So do these, with no generic closure:

- `let mut slot = None; let f = move || slot.is_none(); slot = Some(|| 1u8); f()`: `f` takes
  `slot` by value, whose type has in it a closure written after `f`.
- `let mut slot = None; let f = move || slot.is_none(); slot = Some(f);`: the closure itself.
  The same with a borrow, `|| slot.is_none()`, is refused since 0.145.1, "this closure's type
  would have itself in it" (L2 of `docs/06c-closures.md`); this one is to be refused the same.

## Why

`settle_closures` works out each closure's captures in the order the closures are written,
innermost first (`settle_closure`). How a closure takes a variable depends on whether its type
is `Copy`, a read of a `Copy` value only needs a `&`, and a closure is `Copy` if what it
captured is: so asking it of a closure whose captures aren't worked out yet has no answer, and
the trait solver stops `t` rather than guess. `id`'s body uses `k`, of `keep`'s type, and `keep`
is written after `id`.

## What to do

The captures want the order the lifetimes got in 0.145.1 (`Checker::lifetime_order`): each
closure after those in the types of the variables it captures and of its parameters. The edges
can't come from the closure's fields, which are what's being worked out: they come from the
types of the variables its body names (`typed.binds`, solved) and of its parameters. Where
there's no such order the closure's type would have itself in it, and it's refused with L2's
message, so `lifetime_order`'s own refusal is then only reached by what it alone sees (a
closure in another's result).

`settle_calls`, between the two, has an order of its own to look at: it finds how each call of
a closure gets at it, which wants the kinds of the closures called.

## Tests it wants

- The programs above, and the first with `id` and `keep` either way round.
- `tests/generated/held_closures.rs` writes `keep` before whatever gets at it: a third `Place`
  or a flag that writes the taker first, for the ways that have one (`Taken`, `Passed`,
  `Given`).
- The take-out of 0.145.1's order by what's held (`lifetime_order`'s edges from fields and
  signatures) fails no test but through `has_its_closures_lifetimes`, as every program that
  would need it met this panic first. With this fixed, it should fail one by its verdict.
