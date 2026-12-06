[← Backlog](../BACKLOG.md)

# `collect`, and equality bounds between projections

What's wanted: `it.map(f).collect::<List<String>>()`, as t-fmt wanted for
`names.join(", ")` (its `FRICTION.md`, "No `join`, `map().collect()`"),
and `B: Layer<Num = A::Num>` in t-libs' `nn`, where `Seq` takes the
float's type as a parameter of its own and a model's type says `f32` at
every level (`Seq<f32, Linear<f32>, Seq<f32, Relu<f32>, ..>>`; MNIST's
findings, t-libs' `FRICTION.md`). Step 126 split `collect` off strings in
the libraries for this (D3 of `docs/126-strings.md`).

## Why it's refused

`collect`, in `Iterator`, is

```text
fn collect<C: FromIterator<Item = Self::Item>>(self) -> C with {Self::e, C::e}
```

and `FromIterator`'s `from_iter<I: Iterator<Item = Self::Item>>(it: I) ->
Self`, with an associated effect (`List`'s is `alloc`) and `Item`, as T
has no trait parameters (R2 of the trait-parameters design: `collect`
works with an associated `Item`). Both bounds say a projection equals a
projection, and `Checker::preds` (`src/check/traits/bounds.rs`) refuses
it: "an equality bound can only say a projection is a type without
projections in it (for now)". There's no way around it in a trait: any
`collect` ties the collection's item to the iterator's, `Self::Item`,
which is a projection of `Self` there. (A type constructor parameter,
`C<Self::Item>`, would need higher kinds.)

## Where equality bounds are read (0.134.0)

`eqs: Vec<(Type, Type)>`, projection to type, oriented as a rewrite:

- `Checker::preds` makes them; `self.adts.proj.local` holds a body's, for
  `normalise` (`src/check.rs`, `adts.rs`, `opaque.rs`).
- At a call, `require_eq(s.apply(lhs), s.apply(rhs))`
  (`src/check/traits/methods.rs`, `paths.rs`; `prove.rs:394` for a type's
  bounds): the rhs is substituted but, having had no projections, isn't
  normalised again. With projections it must be.
- Impls: `traits::decider` (an impl's parameter decided by an equality
  bound), `termination.rs`, `implements_at`'s check of an impl's `eqs`
  (`src/traits.rs`), `borrowck.rs:94`, `derive.rs`, `sources.rs`.

## A way in

Rewriting a projection to a projection terminates if the rewrites have no
cycle (`A::X = B::Y` and `B::Y = A::X`), and each projection is said
equal to something once ("said twice" is refused already). Normalising
the rhs after substitution at a call, and a rigid projection on the right
staying rigid, may be most of it for a function's bounds, trait methods'
included; an impl's or a type's bounds with a projection on the right
touch `decider` and termination, and could wait. The note in MNIST's
findings said "classes of equal projections in the environment, which
normalisation consults": orienting each class toward one member is that.

Check, as every trait-system rule: a family with the bound in a trait
method, an impl's method (compared with the trait's), a free function, a
closure, nested; the provider axis (own impl, default, derived, built-in,
another package's); and the interpreter's oracle.
