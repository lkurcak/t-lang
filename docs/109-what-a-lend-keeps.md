# Step 109: what a lend keeps

Code: `Walk::check_behind` and `Walk::call_trees_now` (which places are
lent straight, `Behind::rho`) in `src/check/refine/targs.rs`;
`lend_framed`, `writes`, `owned`, `Writes`, `Checker::framed`,
`read_framed`, `holds_type`, `measure_reads`, `body_reads` and
`body_path` in `src/check/refine.rs`; `congruences` in
`src/check/refine/logic.rs`.

Training networks on MNIST (t-libs' `matrix` and `nn`, t-mnist) found
three things a numeric library needs that the checker refused or
couldn't prove. This step does all three.

## A field lent to its own method

A network is a type, `Seq<A, B>`, layer `a` and then layer `b`, and `b`
must take rows as wide as `a` makes: a refinement of the field,
`b.inputs() == a.outputs()`. `Seq`'s `forward` calls `b`'s, lending
`self.b` straight to it, and that was refused: "can't prove `b.inputs() ==
a.outputs()` of what `forward` may write behind argument `1`: `Self: Layer`
can make or change a value of it".

A call's instantiation of a type parameter `X` (docs/60) is what the
arguments have of it, and where it's lent `&mut`, what's declared of the
place lent, which every value the callee may write there had to have.
`Self: Layer` can make a `Self`, so what `forward` may write there was
anything. But the place lent, `self.b`, is proved again after the call
(step 30), of what `forward` ensures, which says the widths stay; and
until then nothing reads it but `forward`, through the `&mut`. A place of
a concrete type lent so already needed its refinement only after the call.
Now so does one lent as a type parameter's whole value, `&mut X`:

```rust
trait Layer {
    #[measure]
    fn inputs(&self) -> usize;

    #[measure]
    fn outputs(&self) -> usize;

    fn forward(
        &mut self,
        x: { x: usize | x == self.inputs() },
    ) -> { y: usize | y == old(self.outputs()) }
    ensures
        self.inputs() == old(self.inputs()) && self.outputs() == old(self.outputs());
}

#[derive(Copy, Discard)]
struct Wide { i: usize, o: usize }

impl Layer for Wide {
    #[measure]
    fn inputs(&self) -> usize { self.i }

    #[measure]
    fn outputs(&self) -> usize { self.o }

    fn forward(
        &mut self,
        x: { x: usize | x == self.inputs() },
    ) -> { y: usize | y == old(self.outputs()) } {
        let _ = x;
        self.o
    }
}

#[derive(Discard where A: Discard, B: Discard)]
struct Seq<A: Layer, B: Layer> { a: A, b: { b: B | b.inputs() == a.outputs() } }

impl<A: Layer, B: Layer> Layer for Seq<A, B> {
    #[measure]
    fn inputs(&self) -> usize { self.a.inputs() }

    #[measure]
    fn outputs(&self) -> usize { self.b.outputs() }

    fn forward(
        &mut self,
        x: { x: usize | x == self.inputs() },
    ) -> { y: usize | y == old(self.outputs()) } {
        let h = self.a.forward(x);
        self.b.forward(h)
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut net = Seq { a: Wide { i: 3, o: 5 }, b: Wide { i: 5, o: 2 } };
    out.line(&net.forward(3))?; // expect: 2
    Ok(())
}
```

A method that doesn't say the widths stay is refused where it's called,
as the refinement can't be proved again of what it leaves:

```rust,error
trait Layer {
    #[measure]
    fn inputs(&self) -> usize;
    fn grow(&mut self);
}

#[derive(Copy, Discard)]
struct W<B: Layer> { k: usize, b: { b: B | b.inputs() == k } }

impl<B: Layer> W<B> {
    fn poke(&mut self) {
        self.b.grow();
    }
}

fn main() {}
// error: can't prove `b.inputs() == k` for field `b` of `W`
```

Only the place's own refinement waits for the call to return. What's
declared inside the type it's lent as, a list's elements in `&mut X` with
`X = List<{ v: u8 | v < 3 }>`, isn't proved again after, so the
instantiation must still have it; and a place lent as part of what the
`&mut` points to (`&mut Option<X>`), or a reference a call gave rather
than a place, still needs it of every value the callee may write. Errors
that came in pairs, "of what `swap` may write behind argument `b`" and
"for `b` after the call to `swap`", now come as the second alone.

## Framed by the types it writes

A `Matrix<F>` can lend its values as a `&mut [F]` and say its shape
stays, as `rows()` is free in `F`, so nothing written through a `&mut
[F]` can change it (lemma L2 of docs/59). A matrix of `f32`s, concrete,
couldn't: `F` was the only kind of thing the rule knew a result writes.
But a `&mut [f32]` writes `f32`s, into places of type `f32`, and
`rows()` reads a `usize`. So a lend is now *framed* by the types it
writes: `W`, of each `&'a mut W` and `&'a mut [W]` in the result, a type
parameter (free, as before) or a type with no reference in it, whose type
parameters are free. A postcondition can name at return, of what such a
parameter lends, a measure or a field that reads no place of a type the
result writes, nor what's in one:

```rust
use alloc::list::List;

#[derive(Discard)]
struct Matrix { rows: usize, cols: usize, data: { d: List<f32> | d.len() == rows * cols } }

impl Matrix {
    #[measure]
    fn rows(&self) -> usize { self.rows }

    #[measure]
    fn cols(&self) -> usize { self.cols }

    fn as_mut_slice(&mut self) -> { s: &mut [f32] | s.len() == old(self.rows()) * old(self.cols()) }
    ensures
        self.rows() == old(self.rows()) && self.cols() == old(self.cols()),
    { self.data.as_mut_slice() }

    fn get(&self, i: { i: usize | i < self.rows() }, j: { j: usize | j < self.cols() }) -> f32 {
        self.data[i * self.cols + j]
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut m = Matrix { rows: 2, cols: 3, data: List::filled(6, 0.0) };
    let s = m.as_mut_slice();
    s[5] = 1.5;
    out.line(&m.get(1, 2))?; // expect: 1.5
    Ok(())
}
```

What the result writes may be any place of its type that the parameter
reaches: the type doesn't say which. An image's bytes and its depth,
both `u8`s, can't be told apart by it:

```rust,error
use alloc::list::List;

#[derive(Discard)]
struct Image { depth: u8, px: List<u8> }

impl Image {
    fn bytes(&mut self) -> &mut [u8] ensures self.depth == old(self.depth) {
        self.px.as_mut_slice()
    }
}

fn main() {}
// error: `ensures` can't name `self.depth` at return: the result can write values of `u8` through what `self` lends it, until that borrow ends, and `self.depth` is a `u8`; write `old(..)`
```

What a measure reads is followed into its body, through the measures it
calls, at the types they're of: `self.data.len()` reads a `List<f32>`'s
length, a `usize`, as `len` is `List<T>`'s own. A struct written whole
(`&mut Pixel`) is written all through: a field in one (`self.q.r`) may be
in the one written. A value named whole (`self.q == old(self.q)`, step
85) is read all through: one with a written type in it may have changed.
And a type parameter with a bound may be anything, the bound's impl
handing out a `&mut f32` into it, so a read into one isn't framed, nor
one through a trait's measure whose impl isn't known.

A type parameter in what's written may have a bound that only looks at
values, as `Ord` does: a *consumer* (docs/60), whose methods take a value
or a `&` of it and give back nothing of its type. Code generic in it can't
make a reference to a value of it with that, so it's framed as a free one
is (retrospective 23: a B-tree's `Node<K, V>` with `K: Ord` couldn't say
its keys stay as many). A bound that can, as `Pick` (docs/59), can't be:

```rust,error
use alloc::boxed::Box;
use alloc::list::List;

trait Pick {
    fn pick(n: &mut usize) -> &mut Self;
}

#[derive(Discard where K: Discard)]
struct Node<K> { first: Option<Box<Node<K>>>, keys: List<K> }

fn child<K: Pick>(n: &mut Node<K>) -> &mut Option<Box<Node<K>>>
with {}
ensures
    n.keys.len() == old(n.keys.len()),
{ &mut n.first }

fn main() {}
// error: `ensures` can't name `n.keys.len()` at return: the result can write values of `Option<Box<Node<K>>>` through what `n` lends it, until that borrow ends, and `K` is bound by `Pick`
```

### A rule that said more than it should

Step 59 let a postcondition name any field of a lend-framed parameter at
return, as "an integer or a `bool`, never of a free type parameter". Step
85 let a predicate compare whole values, so a field of the type parameter
the result writes could be named: `fn other(&mut self) -> &mut T ensures
self.t == old(self.t)`. No program could break it: a body proves its
postcondition at return, and lending a place into its result forgets it,
so it couldn't make the result point at `t` and prove `t` unchanged. But
the rule was meant to say that from the signature alone, and didn't.
Fields now go by the same rule as measures:
`err_soundness_framed_param_whole.t`.

## Products of equals

The logic has products of two unknowns, a variable each (step 51), and
knows of one what lemmas say: `u == L` makes `u · v` into `L · v`, two
levels deep. So a convolution that knew its output's shape by a chain of
equalities, `zr == z.rows()`, `z.rows() == weights.rows()`,
`weights.rows() == output.c()`, couldn't prove `zr * zc == output.c() *
output.pixels()`; and `rows == n * p` with `pc == p * c` gave nothing of
`rows * c` and `n * pc`, which are both `n · p · c`, a product of three.

Now each variable of a case is also a *monomial*: a product of variables
none of which is a product, each replaced by the least one an equation
chain says it equals, and each that equals a product by that product's
factors, sorted. Two variables of one monomial are equal, which is added
to the case, as a lemma is. Only variables the case has are compared,
so the logic still has no product of three, and what's written still
multiplies two unknowns at most:

```rust
fn need(n: usize, m: { m: usize | m == n }) with {} {
    let _ = (n, m);
}

fn three(
    n: usize,
    p: usize,
    c: usize,
    rows: { r: usize | r == n * p },
    pc: { q: usize | q == p * c },
    len: { l: usize | l == rows * c },
) with {} {
    need(n * pc, len);
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    three(2, 3, 4, 6, 12, 24);
    out.line(&"ok")?; // expect: ok
    Ok(())
}
```

## Why it's sound

- **Lemma M1 (lent whole, proved after).** A place lent straight to a
  call-scoped `&mut X` holds its own refinement when the call begins (A6
  of docs/60), and it's proved again when it returns, of what the
  callee's postconditions say it left (`Walk::post_now`: a refined
  local's, what's declared of the place, and every refined field around
  it, `prove_fields`). In between, nothing reads it but through that
  reference: the borrow is the call's, and unique. The callee, and what
  it gives the reference to, generic code and closures, see a value of
  `X`, of which they know only the instantiation, never the place's
  refinement: a closure given it is walked with the instantiation's
  cases (W7 of docs/63), each a value some argument had, by parametricity
  (A2), so true of what's there. The place's own case is its value at the
  call, which had it. So the refinement holds whenever the place can be
  read by anything that counts on it. What's declared inside `X`'s type
  isn't proved again after, so it's still asked of the instantiation; nor
  is anything of a place lent as part of what the `&mut` points to, or of
  a reference a call gave, which no place is. A lend-framed parameter's
  borrow outlives the call, so its places are asked as before.
- **Lemma L1′ (typed places).** T has no casts of references and no
  transmute: a typed buffer's slots are of its type (docs/09), and every
  reference is made of a place of its type, or from another reference.
  So a `&'a mut W` points to a place of type `W`, and what's written
  through it, until the borrow ends, is values of `W` in places of type
  `W`, and so what's in such places. Where `W` has type parameters, each
  is free, or bound only by consumers, whose methods give back nothing of
  its type (retrospective 23), so generic code makes a `&mut W` only of a
  place declared of type `W` (lemma L1 of docs/59); another bound could
  make one of any place (`Pick`, docs/59), which is why no parameter may
  have one. A `W` with no reference in it holds nothing outside its
  place.
- **Lemma L2′ (framed reads).** Places of different types on one path of
  a value are different places, and a place of type `W`'s parts are in it.
  A measure, or a field, whose every read is by a path with no place of a
  written type on it, nor of a type parameter with a bound (which may be
  one), and whose whole values have none in them, reads none of what the
  result writes: so it has the same value when the borrow ends as at
  return, which is lemma L3 of docs/59 again. A measure's reads are its
  body's, at the types it's of, through the measures it calls; a trait's
  measure whose impl isn't known, or a body the walk of reads can't
  follow, isn't framed.
- **Lemma N1 (monomials).** If a case's equations hold, each variable is
  the product of its monomial's variables: by induction on the expansion,
  as a chain of `x == y` is equality, a product variable is its factors'
  product, and `x == u · v` puts that product for `x`. A cycle or a
  monomial past eight factors stops at the variable itself, which is
  still what it equals. So two variables of one monomial are equal in
  every integer solution of the case, and the fact added is a theorem of
  it, as every lemma of docs/51 is: the procedure stays sound and
  incomplete.
- **The interpreter checks.** `t run --interp` checks every refinement
  and every postcondition it can, of every value: the families below run
  each program they don't refuse.
- **Belt and braces.** Three checks no program needs to be refused: a
  lend-framed parameter's place isn't excused (M1), though the proof
  after the call refuses what that would let through, so
  `err_soundness_lend_whole_kept.t` tells it only by its first error; a
  `W` with a reference in it isn't framed, though what's behind the
  reference is reached only through a place of type `W`; and a trait's
  measure with no body, at a type that isn't a parameter but whose impl
  isn't found, reads what isn't known, which T's bounds, of type
  parameters only, can't bring about. They keep the lemmas short.

The adversarial tests are `tests/t/err_soundness_lend_whole_*.t`,
`err_soundness_framed_*.t` and `err_products_not_equal.t`; the families
are `tests/generated/lent_whole.rs` (a callee's other ways to a value of
`X` × keeping or breaking × the place lent) and
`tests/generated/framed.rs` (each written type × each thing named), and
`generated_products_agree_with_finite_models` in the logic's tests,
against a finite model of products.

## What it doesn't do

- **A lend-framed parameter's place**, lent as a whole `&mut X` whose
  borrow outlives the call: what's written through the result must still
  have its refinement at the call.
- **Places a result reaches that its type can't tell apart.** An image's
  bytes and its depth are both `u8`s; a `List<usize>`'s length is a
  `usize` like what its slice writes. A rule that knew which places the
  result reaches would need regions of places, view types (Matsakis).
- **References in what's written**: a `&'a mut Option<&'a u8>` isn't
  framed.
- **Products of three or more unknowns** in what's written: the owner's
  decision, D2. Name the product of two, `pixels == h * w`, and say the
  next of it, `size == c * pixels`.
- **Products equal by more than equations**: `x <= y && y <= x` counts,
  but `x + z == y + z` doesn't, nor `x == 2 * y` as a factor's equal.

## Decisions

- **D1 (owner's): any written type**, a type parameter or a type with no
  reference whose type parameters are free, rather than scalars only (an
  `&mut [Pixel]` and an `&mut Option<T>` count too) or the type
  parameters alone (concrete containers kept generic to say what their
  lends keep).
- **D2 (owner's): products of two in what's written**, the normal form
  working on what's derived, rather than products of any number: bounds
  of three-way products would need lemmas of products of products, more
  cases, and would mostly fail to prove.
- **D3 (Claude's): only a call-scoped parameter's place waits**, not a
  lend-framed one's, whose borrow outlives the call and whose writes
  through the result are checked against the instantiation.
- **D4 (Claude's): fields go by the measures' rule**, which closes what
  step 85 opened, rather than by their type alone.

## Exercises

1. `swap(&mut a, &mut b)` with `a: { v: u32 | v > 0 }` and `b: u32` is
   now accepted when `b` is 5, and refused when it's 0. Which postcondition
   of `swap` makes the difference, and where is the error?
2. An image's `bytes(&mut self) -> &mut [u8]` can say `self.px.len()`
   stays, of a `List<u8>`. A list of indices, `List<usize>`, lending its
   values as a `&mut [usize]`, can't say its length stays. Find the read
   that differs, and say why the rule can't tell the two apart.
3. Write a `Picture { a: Pixel, b: Pixel, count: usize }` with `fn
   first(&mut self) -> &mut Pixel` that says `count` stays. Can it say
   `b.r` stays? What would the checker need to know to let it?
4. From `a == b`, `b == c` and `d == a * e`, which products does the normal
   form make equal to `d`? Check your answer with a `need` as above.

## Reading

- Reynolds, *Types, Abstraction and Parametric Polymorphism* (1983):
  lemma M1's instantiation is a free theorem, as in docs/60.
- Pierce, *Types and Programming Languages* (2002), chapter 13 on
  references: typed stores, which L1′ is.
- Matsakis, *View types for Rust* (blog, 2021): saying which fields a
  borrow reaches, which framing by types approximates.
- Nelson and Oppen, *Fast Decision Procedures Based on Congruence
  Closure* (1980): N1's union of equal variables, and products of equals
  being equal, is congruence closure for one function.
