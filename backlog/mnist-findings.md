# What MNIST found

Writing t-libs' `matrix` and `nn` and training them on MNIST (t-mnist,
0.116.0, 2026-11-30) found two checker bugs, fixed in 0.116.1, and the gaps
below. The evidence is in t-libs' `FRICTION.md` ("Matrices and neural
networks") and t-mnist's. Ranked by what they cost a numeric library.

## 1. A struct's invariant over a generic field, kept across lending the field to its own method

`struct Seq<A: Layer, B: Layer> { a: A, b: { b: B | b.inputs() ==
a.outputs() } }`, then `self.b.forward(h)` in `Seq`'s own `forward`:
"can't prove `b.inputs() == a.outputs()` of what `forward` may write behind
argument `1`: `Self: Layer` can make or change a value of it", though
`forward` ensures `self.inputs() == old(self.inputs())`.

The place lent is `self.b`, straight to a call-scoped `&mut self`. For a
position whose type isn't a type parameter's, `Walk::call_trees_now`
skips it and proves its declared refinement again after the call, from
the callee's postconditions (`Walk::post`). Where `Self` is instantiated
with the refined type, `check_behind` asks every value of `Self` the
callee may write to have the refinement, with no such exemption, and a
generic callee proves nothing of `a`. The exemption should hold there
too, for the position that's exactly the lent place: the callee's other
writes of `Self` are at positions the occurrence analysis already finds.
Needs its soundness argument (docs/60, docs/63's W lemmas) and a family
varying where else `Self` occurs (another `&mut Self`, a result, inside an
`Option`).

Workaround in `nn`: `Seq::new` asks for the fit, the struct doesn't keep
it, `forward` compares the widths again.

## 2. Framing a lend by the types it can write

`impl Matrix { fn as_mut_slice(&mut self) -> &mut [f32] ensures
self.rows() == old(self.rows()) }` is refused ("`ensures` can't name
`self` at return: the borrow it's lent can outlive the call"); `Matrix<F>`
with `&mut [F]` is accepted, as `rows()` is free in `F` (lemma L2 of
docs/59-lends.md). The rule could frame by types instead: what's written
through the result is values of the types it can reach by `&mut` (`f32`
here), and a measure reading only places of other types (`rows: usize`)
can't change. Parametricity is the special case where the type is a
parameter. Every concrete container with a lend hits it (an image of
`u8`s, a matrix of `f32`s); the workaround is to make it generic.

## 3. Products in the logic: equal factors, and the order of factors

From `z.rows() == o.c()` and `z.cols() == o.pixels()`, the logic doesn't
derive `z.rows() * z.cols() == o.c() * o.pixels()`, and from `rows == n *
p` it doesn't derive `rows * c == n * (p * c)`. A normal form of products
as monomials (atoms sorted, equal atoms substituted) would give both,
within the existing "products of two unknowns" fragment where they fit.
Workarounds: an explicit length check, `Matrix::reshape`'s run-time count.

## 4. Equality bounds between projections

`B: Layer<Num = A::Num>` says "an equality bound can only say a
projection is a type without projections in it (for now)". So `Seq` takes
the float's type as a parameter of its own, and a model's type says `f32`
at every level (`Seq<f32, Linear<f32>, Seq<f32, Relu<f32>, ..>>`). Two
rigid projections said equal would need classes of equal projections in
the environment, which normalisation consults.

## 5. Smaller ones

- `panic` takes a `&str`: a message with values in it needs
  `panic(String::of(&f"..").as_str())`, which allocates. A `panic` of
  anything `Display`, written to stderr as it's raised, wouldn't.
- `for` takes no `invariant`: a local written in the loop loses what's
  known of it unless its `let` says it in its type, which the message
  ("facts from before this loop are not assumed") doesn't suggest.
- Strings: `&String` isn't a `&str` (`dir.as_str()`), a `String` can't be
  compared with a literal (`model.as_str() == "linear"`), and an `f".."`
  becomes a `String` only by `String::of(&f"..")`.
