[← Backlog](../BACKLOG.md)

# Traits with type parameters

Decided on 12 Nov 2026 (0.83.0): not now. No program wanted them, and core needs none: `Fn` is an
associated signature, and `Eq` and `Ord` being of one type is what lets `x == 1` infer. The
trigger is a library trait that can't be written with associated types and generic methods.
Adding them later breaks nothing. This is what the design pass found, for then.

## Repeated parameters are the trouble

Resolution ignores lifetimes, so a parameter repeated across an impl's head equates regions that
nothing checks: a reflexive `impl<T> Borrow<T> for T` proves `&'x u8: Borrow<&'static u8>`, and a
use after free follows. So:

1. First, heads linear over the tuple (Self, args). That gives `Index<usize>` and
   `Index<Range<usize>>` for `List<T>`, `Mul<i64> for Vec2`, and conversions between concrete
   types. It rules out the reflexive `Borrow` and `From`, `From<T> for Option<T>`, and so a `?`
   that converts.
2. Later, as its own step, resolution that knows regions: a head with a repeated parameter gives
   the borrow checker equalities to check. It needs a place to check them wherever something is
   proved. The same would allow `Pair<'a, 'a>` heads and traits with lifetime parameters.

## The rules, when they're built

- Coherence unifies the tuple. The orphan rule stays: the trait or Self's head is local, and the
  arguments don't count.
- Termination (Paterson's conditions) is over the tuple. Sealed refutation unifies tuples.
- No functional dependencies. A projection carries the arguments: `<T as Tr<X>>::A`.
- A parameter in an argument of a bound that isn't a marker isn't free, for the free theorems.
- No refinements in arguments. `unsized` is allowed; effect, const and lifetime parameters aren't.
- With `T: Tr<A> + Tr<B>`, `x.m()` is ambiguous: call it by its path.

## What stays decided

- `?` never converts: a closure's error type is decided by its `?`, and with `From` it would be
  an obligation that decides nothing. `map_err` keeps conversions in sight.
- `x[a..b]` stays `slice(a..b)`. `Index<Idx>` needs preconditions of the trait's own besides, as
  `index`'s differs for each impl.
