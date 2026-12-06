# Step 127: `collect`, and equality bounds between projections

Code: `core::iter::FromIterator` and `Iterator::collect` (`core/iter.t`),
and the impls for `List`, `String`, `Map` and `Set` (`alloc/list.t`,
`alloc/string.t`, `alloc/map.t`, `alloc/set.t`); `Checker::preds`
(`src/check/traits/bounds.rs`), `traits::comes_back` (`src/traits.rs`),
`Checker::eqs_end` and `Checker::bounds_end`
(`src/check/traits/termination.rs`), and `Signature::feeds_sink` and
`sources::sink` (`src/check/refine/sources.rs`).

t-fmt filled a list by a `for` and `push` where `map` and `collect` would
do, and t-libs' `nn` gave its `Seq` of two layers a parameter of its own
for their numbers' type, so a model's type said `f32` at every level:
`Seq<f32, Linear<f32>, Seq<f32, Relu<f32>, ..>>`. Both wanted to say that
one associated type is another, `C::Item` is `Self::Item`, `B::Num` is
`A::Num`, and an equality bound could only say a projection is a type
with no projections in it. Now it can say any type, and:

```rust
use alloc::list::List;
use alloc::map::Map;
use alloc::string::String;

trait Layer {
    type Num: Float;

    fn apply(&self, x: Self::Num) -> Self::Num;
}

#[derive(Discard)]
struct Scale<F: Float> { k: F }

impl<F: Float> Layer for Scale<F> {
    type Num = F;

    fn apply(&self, x: F) -> F { x * self.k }
}

/// Two layers whose numbers are of one type, whatever it is.
#[derive(Discard where A: Discard, B: Discard)]
struct Seq<A: Layer, B: Layer<Num = A::Num>> { a: A, b: B }

impl<A: Layer, B: Layer<Num = A::Num>> Layer for Seq<A, B> {
    type Num = A::Num;

    fn apply(&self, x: A::Num) -> A::Num { self.b.apply(self.a.apply(x)) }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l = (0usize..5).map(|x| x * x).collect::<List<usize>>();
    out.line(&l.join(" "))?; // expect: 0 1 4 9 16
    let s: String = "a-b-c".chars().filter(|c: &char| *c != '-').collect();
    out.line(&s)?; // expect: abc
    let m: Map<usize, char> = "abc".chars().enumerate().collect();
    out.line(&f"{m:?}")?; // expect: {0: 'a', 1: 'b', 2: 'c'}
    let net = Seq { a: Scale { k: 3.0f32 }, b: Scale { k: 0.5f32 } };
    out.line(&net.apply(2.0))?; // expect: 3.0
    Ok(())
}
```

- **`it.collect()`** puts the values of an iterator, in order, in a
  collection `C` made of them, whichever `C` is said: by a `let`'s type,
  a result's, or `collect::<C>()`. `C` implements `FromIterator`, whose
  `Item` is what it's made of: a `List<T>` of `T`s, a `String` of
  `char`s, a `Map<K, V>` of `(K, V)` pairs, a later value of a key
  replacing an earlier one, a `Set<K>` of `K`s, a value given again
  thrown away. `collect` does what iterating does and what `C`'s `e`
  says, `alloc` of each of those four.
- **`FromIterator`** is a collection made a value at a time: `empty()`
  makes one with nothing in it, and `push(x)` puts `x` in after the
  rest. A program's own collection implements it, and `collect` makes
  that too.
- **An equality bound can say a projection is any type,** projections
  in it or not: `C: FromIterator<Item = Self::Item>`, `B: Layer<Num =
  A::Num>`, in a function's bounds or `where`, an impl's, a trait
  method's, a struct's or an enum's, and an opaque type's: `-> impl
  Iterator<Item = I::Item>`.

## What a bound between projections says

`B: Layer<Num = A::Num>` says the two projections are one type. Inside,
`B::Num` is worked out to `A::Num` as `T::Item` was worked out to `i64`
for `T: Iter<Item = i64>`: a value of one is a value of the other. Where
it's used, it's what must hold of the types given: `Seq { a: Scale { k:
3.0f32 }, b: Scale { k: 0.5f64 } }` is refused, `<Scale<f64> as
Layer>::Num` is `f64`, but `Seq` needs it to be `f32`; a generic caller
must say it, or say each is the same type.

Each bound is a rewrite, left to right, and working a type out applies
them, each once on the way, so it always ends. But what it ends at can
be wrong where bounds come back to their own left side: `A: Tr<X =
B::X>, B: Tr<X = A::X>` would work `A::X` out to `A::X` and `B::X` to
`B::X`, and say the two differ; `T: Tr<X = <T::X as Two>::Y>` would give
`<T::X as Two>::Y` for `T::X` and something bigger each time it's worked
out again. So such bounds are refused, where they're written:

```text
error: equality bounds `A::X = B::X`, `B::X = A::X` go round: working
       out each one's right side comes back to the left of another, and
       so to its own; say that they're equal once, with one bound
 --> main.t:5:16
  |
5 | fn f<A: Tr<X = B::X>, B: Tr<X = A::X>>(x: A::X) -> B::X { x }
  |                ^^^^
```

Coming back is found by working each right side out as anything is
worked out, with the other bounds and the impls, and seeing whether it
gets to a projection it's on the way from: so it's found through an impl
too, `T: Has<X = <W<T> as Tr>::Y>` where `W<U>`'s `Y` is `Box<U::X>`
says `T::X` is `Box<T::X>`. A bound is looked at when it's made, with
the impls known then. An impl's bounds are made as the impls are
collected, so they're looked at again once all are, before its methods',
which have them in them. A function's, a method's among them, and an
opaque type's are made after that. A struct's or a trait method's are
made before any impl is known, and can't name one: a projection on a
type no impl works out then is an error as it's resolved, `` `W<T>`
doesn't implement `Tr`, so `<W<T> as Tr>::Y` means nothing ``, and one
on a parameter whose bound says it implements the trait stays as it is,
whatever impls come.

## `FromIterator`, a value at a time

Rust's `FromIterator` has one method, `from_iter<I: IntoIterator>(it:
I)`, which takes the iterator. T's can't: a method generic in a type of
its own, called on a type parameter, is given that type by whichever impl
that turns out to be, and T refuses a program where that type can grow
each time round (lemma R2 of docs/29-closed-and-sealed-traits.md).
`collect` would give `from_iter` its own `Self`, an adapter such as
`Map<Split<P>, F>`, bigger than what the adapter's impl was given, and
alloc's `str::replace`, which goes through `Split<P>`, closed a cycle.
So would any `collect` inside an impl's generic method through a
closure, whose type holds the method's type parameter:

```rust
use alloc::string::String;

trait Show {
    fn show<K: Copy>(&self, k: K) -> String with alloc;
}

#[derive(Discard)]
struct Grid { cells: [u8; 3] }

impl Show for Grid {
    fn show<K: Copy>(&self, k: K) -> String with alloc {
        self.cells.iter().map(|c| {
            let _k = k;
            if *c > 0 { '#' } else { '.' }
        }).collect()
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&(Grid { cells: [1, 0, 1] }).show(7u8))?; // expect: #.#
    Ok(())
}
```

So `FromIterator` has no generic method: `collect` makes an empty one
and pushes each value,

```text
fn collect<C: FromIterator<Item = Self::Item>>(self) -> C with {Self::e, C::e}
where
    Self: Discard,
{
    let mut c = C::empty();
    for x in self {
        c.push(x);
    }
    c
}
```

and nothing is given to an impl but values. What it costs: a collection
never sees the iterator, so it can't make room for all its values first,
or stop it early.

## What `collect` gives a collection

The walk knows what an adapter gives from what its iterator gives, and
what its closure makes of that (docs/82-item-invariants.md): `(0..n)
.rev()` gives values below `n`. That rests on lemma I4′ of
docs/83-sources.md, that the methods of `Iterator` get an iterator's
items only from its protocol, never from anywhere else to give a closure
it holds; and `protocol_methods_harmless` refused any method of
`Iterator` whose bounds say what its `Self::Item` is, as `collect`'s
does, which would have left no adapter's items known.

What `collect`'s bound lets it do is give its items to `C`: a value of
`C::Item` comes from nowhere but `C`'s methods, and `FromIterator`'s give
none back. `push` takes one, and `empty` gives a `C`, which holds them.
That's a *sink*: a trait whose associated type is bounded by markers
alone, whose supertraits make no values, and in whose methods' signatures
a projection of `Self` is only a parameter's, there to be read. So an
equality between a method's items and a sink's associated type, of a
type parameter of the method's own that's bounded by nothing else and
only given back, gives it no item (`Signature::feeds_sink`), and the
adapters' items are known as before.

## Why it's sound

- **N1 (it ends).** Working a type out applies each bound at most once
  on the way to what it's working out, and an impl's associated type is
  on smaller types or lower in an order of traits (`assoc_termination`):
  so it ends, whatever the bounds.
- **N2 (a normal form).** If no bound's right side, worked out with the
  others and the impls, comes back to a projection it's on the way from,
  then using each once gives what using them all as often as they apply
  would: no projection in what it gives is a bound's left side or worked
  out by an impl. Every projection it gives was looked up in the bounds
  still to use, so one left out, being on the way, is a bound that comes
  back, and `comes_back` runs that same work-out, with the same bounds,
  impls and bounds in scope, at the bound: once all the impls it can
  reach are known, as a set that can name an impl still to come is
  looked at again when they are. So working a type out twice
  gives what working it once does, `shallow`'s loop ends, and two types
  the bounds make equal by rewriting meet.
- **C1 (where it's used).** A bound is what each use proves, with both
  sides worked out with the user's own bounds: a call's goals
  (`require_eq`), an impl's at a type (`implements_at`'s `fits`), a
  struct's wherever its type is (`well_formed`). Inside, the equalities
  the body counts on follow from its bounds and the impls, so they hold
  of the types of every use whose bounds hold, as the body's typing
  needs. The borrow checker relates the regions of both sides at each
  call, worked out with the call's (`borrowck/build.rs`): `collect`'s
  list of references holds what its iterator's items borrow.
- **D (deciding an impl's parameter).** A parameter an impl's type
  doesn't have is decided by a bound only where it isn't under a
  projection (`decidable`), so a bound with one on its right decides
  nothing it didn't, and is checked at each type as any other.
- **R2 (no generic method given more).** `FromIterator` has no method
  generic in a type of its own, so `collect` gives no impl a type, and
  the graph of what monomorphisation copies is as before.
- **I5 (a sink gives no item).** By P1 of docs/83, a value of `C::A` a
  method has came from a parameter, a field, a bound's method, an
  equality or a closure. `C` is a parameter of nothing and a field of
  nothing; its only bound but markers is `T`, a sink, whose methods give
  back, write back and give closures nothing with a projection of `Self`
  in it, and whose supertraits make nothing; `A` is bounded by markers
  alone; and the only equality with `C::A` in it is this one, which says
  it's the method's items: so the items it has of type `C::A` are those
  it had. `sink` reads the trait as it is, so a method added to
  `FromIterator` that gave one back would leave no adapter's items known,
  not a hole.

## Tests

`tests/t/collect.t` collects into each of alloc's collections and a
program's own, generic in the iterator and not, of references and of
nothing; `collect_in_generic_method.t` is R2's case;
`projection_equalities.t` has the bound in a struct, an impl, a
function and through a third, and an opaque type's `Item` that's its
parameter's. The refusals: `err_eq_bound_itself.t`,
`err_eq_bounds_each_other.t`, `err_eq_bound_through_impl.t`,
`err_eq_bound_impl_through_impl.t` and
`err_eq_bound_method_through_impl.t` (N2, the impl's found once the
impls are all known, and said of the impl); `err_eq_bound_not_held.t` and
`err_eq_bound_struct_not_held.t` (C1); `err_soundness_collect_outlives.t`
(C1's regions); `err_soundness_collect_refined.t` (what's collected
isn't taken to be refined); `err_soundness_opaque_eq_projection.t`;
`err_collect_override_bound.t` and `err_collect_effects.t`.

The family `tests/generated/projection_eqs.rs` puts the bound in each
place one can be, a function's bounds and `where`, an inherent impl's, a
struct's, a trait impl's, a trait method's with a default body, an impl's
method saying it at its type, a nested function's, an opaque type's, and
a closure in a function with it; gives `B`'s impl by its own, by a
blanket impl of a generic type, through `&T`, whose `Num` is `T::Num`,
and from another package; and uses it from `main` and from generic
functions that say the same, say less, say both are `u8`, or say it
through a third: 400 programs, each refused where the bound doesn't hold
or isn't said, and run by the interpreter where it is. A second puts
each kind of bound that goes round in each place bounds are said.

## What it doesn't do

- **What's collected isn't known to be refined.** `let l: List<{ x: u8
  | x < 3 }> = it.collect()` isn't proved even where `it`'s items are
  each below 3: `C` is made by `empty`, a method of its bound, which by
  lemma A2 of docs/60-refined-type-arguments.md the walk can't follow,
  so no refinement of what's in it is taken. A sink's values come from
  what's pushed, which is what `collect`'s iterator gives; once a program
  needs it, the walk could take that.
- **No collecting `Result`s.** Rust's `Result<Vec<T>, E>: FromIterator`
  stops at the first error. A collection here can't stop its iterator: a
  method saying it's done, which `collect` asks after each `push`, would
  let it.
- **No room made first.** A list grows as it's pushed to, doubling,
  where Rust's `collect` makes room for an exact-size iterator's values
  first. A `FromIterator` method taking how many there are at least would
  let it.
- **Bounds that say two projections are each other are refused,** not
  taken as one class: one bound says it. Classes of equal projections,
  each worked out to one of its members, would take them, and would be
  needed where a bound's left side is itself worked out differently (`<T
  as Tr>::X = ..` beside `T: Tr<X = ..>`), which today leaves the first
  as written.
- **A struct's bounds can't name a projection of its own package's
  impls,** as before: they're made before the impls are known.

## Decisions

- **D1 (the owner's): `FromIterator` is a value at a time,** `empty` and
  `push`, not Rust's `from_iter` of an iterator: R2 holds as it is, and
  a `collect` in a generic method checks.
- **D2 (the owner's): a `String` is collected from `char`s.** T has no
  trait parameters, so a type is made of one `Item`; strings are joined
  by `join` (docs/126-strings.md).
- **D3 (the owner's): t-libs' `Seq` has no parameter for its numbers,**
  `Seq<A, B>` with `B: Layer<Num = A::Num>`, in this step, with t-mnist
  and t-maze.
- **D4 (Claude's): bounds that come back are refused, where they're
  written,** rather than worked out as far as they go: a bound that says
  a type has itself in it can't hold, and two that say each other are one
  bound twice.
- **D5 (Claude's): `FromIterator` isn't in the prelude.** `collect` is
  `Iterator`'s, so using it names nothing; implementing it is rarer, and
  names it with a `use`, as `Display` is named.
- **D6 (Claude's): a map keeps a key's later value, and a set its first
  value,** as `insert` does each, and as Rust's do.

## Exercises

1. Why does `C: FromIterator<Item = Self::Item>` need its right side to
   be a projection, rather than a type parameter of `collect`'s own,
   `fn collect<T, C: FromIterator<Item = T>>(self) -> C where Self:
   Iterator<Item = T>`? What would the `where` clause be?
2. `A: Tr<X = B::X>, B: Tr<X = u8>` is accepted. Work `A::X` out by hand,
   each bound once. Now add `C: Tr<X = A::X>` and work out `C::X`.
3. Write a `FromIterator` for a `Count` that keeps how many values it's
   given. Is it a sink? Add a method `last(&self) -> Option<Self::Item>`
   and say which adapter's items the walk would then stop knowing, and
   why it must.
4. A `Result<List<T>, E>` can be collected with `empty` and `push`
   alone, by keeping the first error. What does it do that Rust's
   doesn't, with `it.map(parse)` where `parse` prints what it parses?

## Reading

- The Rust reference, *Associated items*, and the standard library's
  `FromIterator` and `Extend`, which a value-at-a-time `FromIterator` is
  the second of, with `Default`.
- Franz Baader and Tobias Nipkow, *Term Rewriting and All That* (1998):
  termination, normal forms and confluence of rewrite systems, which
  equality bounds oriented left to right are one of.
- Tom Schrijvers, Simon Peyton Jones, Martin Sulzmann and Dimitrios
  Vytiniotis, "Complete and Decidable Type Inference for GADTs" (ICFP
  2009), and the GHC type families papers it builds on: given equalities
  between type families, and why GHC refuses those that loop.
