# Step 116: what a call says of what its reference points to

Code: `Walk::pointee_of` (`src/check/refine.rs`), which makes the value a
shared reference or a box a call gave points to, the first time it's read;
`Walk::set`, which puts it, or what a place a reference was borrowed of
holds, at a variable's place `*w`; `Walk::settle_shared`
(`src/check/refine/mir.rs`), which reads that place where branches meet;
and `Slot::spent`, which keeps the walk from reading through a temporary
after something was written or lent `&mut` through it.

A function can say what the reference it gives points to, with a measure:
t-libs' `nn` says a layer's weights are a matrix of as many rows as the
layer has inputs. Until now that was lost where it was called. Each time
the walk followed a reference it knew nothing of, it found a new value
there, so what the call said was of one value and the `rows()` read after
of another. `nn_gpu`, which copies a layer to the GPU, checked the shape
again when it ran, and panicked if it was wrong:

```rust
#[derive(Discard)]
struct Matrix { rows: usize }

impl Matrix {
    #[measure]
    fn rows(&self) -> usize { self.rows }
}

#[derive(Discard)]
struct Layer { w: Matrix }

impl Layer {
    #[measure]
    fn inputs(&self) -> usize { self.w.rows }

    fn weights(&self) -> { w: &Matrix | w.rows() == self.inputs() } { &self.w }
}

fn rows(l: &Layer) -> { n: usize | n == l.inputs() } with {} {
    l.weights().rows() // on 0.123: can't prove `n == l.inputs()`
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let l = Layer { w: Matrix { rows: 3 } };
    out.line(&rows(&l))?; // expect: 3
    let w = l.weights();
    out.line(&w.rows())?; // expect: 3
    Ok(())
}
```

A slice's length was known, as its `len()` is of the reference, which
carries it; and so was a measure of a reference parameter, whose place the
walk follows. It was what a call gave that the walk had nowhere to keep.

## One value behind a shared reference

What a shared reference points to can't change while the reference lives:
the borrow checker lets nothing write it, but into a cell, and what's in a
cell nothing in a refinement can name (lemma K1 of docs/37-cell.md). So a
reference the walk knows nothing of, as a call's result, points to one
value: the walk makes it once, a value nothing's known of but what its type
says, and finds it each time the reference is followed, by a `*`, a field,
a method's `&self` or a measure's body. What the call's refinement says of
the reference is of that value, and so is every measure read of it after.

It's made the first time it's read, not when the reference is. A type that
holds itself through a box, as t-fmt's `Expr` does in each of its
variants, would otherwise be made whole at every call that gives one: each
variant's boxes, each of their variants' boxes, to wherever the type
repeats. Made with the reference, `t check` of t-fmt took 43 s rather
than 6, and with no stop at a repeated type it never ended.

It's the same wherever the reference goes: kept in a variable, where it's
the place `*w`, as a reference to a value was since step 60; in a struct a
call gives, `p.a.rows()`; in an `Option`, whose refinement of its type
argument says it, `l.first().unwrap().rows()`; and of a measure from
another module, whose body the walk doesn't see, which is known by the
value it's of.

## Where branches meet

A reference each branch borrowed of a different place, `if c { a } else {
b }`, points after to whichever place's value the branch taken left. The
walk joins values without reading places, which it has there only as the
branches left them merged; so where a temporary holds such a reference, it
reads each branch's place first, on that branch, and joins those
(`settle_shared`), as it joins any two values. A variable a reference is
assigned to, in a branch or not, has what the place holds put at `*w`,
which a join keeps as it keeps every place:

```rust
#[derive(Discard)]
struct M { r: usize }

fn either(c: bool, a: &M, b: &M) -> { r: usize | r == 3 } with {} {
    if a.r != 3 || b.r != 3 {
        return 3;
    }
    let mut w = a;
    if c {
        w = b;
    }
    w.r // on 0.123: can't prove `r == 3`
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&either(true, &M { r: 3 }, &M { r: 3 }))?; // expect: 3
    Ok(())
}
```

## A box

A box owns what it points to, which is part of its value: written only
through the box. So a box nothing's known of, as a call gives, has a value
in it too, which a variable or a field it's moved to keeps at the place
`*b`, and one it's moved to from there (since 0.126.1). A write through
it, or a `&mut` lent of it, forgets it there, as of any place:

```rust,error
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

impl M {
    #[measure]
    fn rows(&self) -> usize { self.r }
}

fn boxed(n: usize) -> { b: Box<M> | b.rows() == n } with alloc { Box::new(M { r: n }) }

fn main() with alloc {
    let mut b = boxed(3);
    let k: { k: usize | k == 3 } = b.rows();
    b.r = 4;
    let j: { j: usize | j == 3 } = b.rows(); // error: can't prove `j == 3`
    let _ = (k, j);
}
```

## What's moved out of a variable

A box moved out of a variable `b`, or a shared reference copied from one,
into a value the walk holds that isn't a variable's, as a tuple being made
or a call's argument, points to the place `*b` while it's held: what `b`
owns, until `b` is given a new value. Then `*b` is in the new box, and the
one moved out still holds what it held. So before `b` is written, what's
at `*b` is read and is what the value held points to from then on. Until
0.126.1 it wasn't, and the old box was read as the new one
(retrospective 25):

```rust,error
use alloc::boxed::Box;

#[derive(Discard)]
struct M { r: usize }

fn need3(k: { k: usize | k == 3 }) -> usize with {} { k }

fn main() with alloc {
    let mut b = Box::new(M { r: 5 });
    let k = (
        b,
        {
            b = Box::new(M { r: 3 });
            1u8
        },
    ).0.r;
    let _ = need3(k); // error: can't prove `k == 3`
    let _ = b;
}
```

What's known is the old box's, so a `need5` there would be proved.

## Not through a `&mut`

What a `&mut` points to can change through it, as long as it lives. A
`&mut` a call gives is still one the walk knows nothing behind: a function
that gives `{ w: &mut M | w.rows() == 3 }` can't prove it today either, as
giving back its `&mut` parameter lends what it points to, which forgets it.
Both wait for a program that needs them.

## Why it's sound

- **Lemma R1 (one value behind a shared reference).** While a shared
  reference lives, what it points to isn't written, but into a cell
  (docs/05, docs/37), and no refinement or measure reads what's in a cell:
  `Cell` and `Unsafe` keep their fields private, and a measure's body
  reads only fields and measures (K1). So a measure of what a reference
  points to, read at two points while it lives, is the same, as is every
  field a refinement can name. The walk gives a shared reference it knows
  nothing of one value behind it, which every `*` of it finds. That's what
  it already assumed of a shared reference parameter, whose place `*l` it
  reads once and keeps, and of a variable bound to a reference to a value
  (`Walk::set`, since step 60): the same assumption, at the reference's
  value rather than at a place. And of a reference borrowed of a place:
  what's at `*w`, or what a temporary's reference is joined as, is the
  place's value where it was borrowed, which it keeps while the reference
  lives.
- **Lemma R2 (a box's value is its own).** What a box points to is part of
  the box's value: nothing else points to it, so it's written only through
  the box. In a variable or a field, the box is followed at its place, as
  `*b`, which a write through it or a `&mut` lent of it forgets (`kill`),
  as it does any place. In a temporary, which is an expression's value
  given to the expression around it (docs/65), nothing reads through it
  after it's written or lent through: the walk marks a temporary so
  changed (`Slot::spent`), and fails closed, with an internal error, if
  anything reads through it after, or through a copy of it. Nothing in
  the tests or the generated families does.
- **Lemma R3 (made when read).** What a reference points to is made when
  it's first read, and what a reference in that points to when that's
  read: as deep as the program reads, never deeper, so a type that holds a
  reference to itself, `struct Node<'a> { next: Option<&'a Node<'a>> }`,
  ends where the reading does. `set`, which puts it at a variable's place
  `*w` before anything reads it, doesn't put a value of a type it's
  already putting one of: there it would never end. Those places are
  read as places nothing's known of, a new value: what isn't known, which
  is never wrong, only less.
- **Lemma R5 (one value, wherever it's read).** What the reference points
  to is kept by the reference's object, as a measure of an object is
  (`Walk::measured`), whichever path reads it. Its variables are new where
  it's made, so what's said of them is said on a path, as a fact of that
  path, and is known only where that is; and an object is one value on
  every path that has it, so the value is the reference's on each. What
  its type says of it, said in making it, is said again on a path that
  doesn't know it (a token, `tok == 1`, as `assume_tree`'s, tells): a
  path never knows less of it than of the new value 0.123 made at each
  read.
- **Lemma R4 (what a reference says stays).** What's declared behind a
  reference, a refinement of the type it points to, is still kept on the
  reference's object (`Walk::trees`) as well as said of the value behind
  it, so a write through it, as through a box a call gave, is still
  checked against it (lemma W2 of docs/63-what-is-declared.md).
- **Lemma R6 (what's moved out points where it did).** A place behind a
  reference or a box at a variable or in it, `*b` or `*w.a`, is the
  variable's while it holds that reference or box, and another place once
  the variable, or the field the reference is in, is written. A value the
  walk holds outside places, a temporary's (docs/65), a scrutinee's pinned
  as it was matched (docs/70), or a capture of a closure walked at its
  call, may name such a place, as a box moved out or a reference copied
  does. Before any place `p` is written or lent `&mut` (`kill`), each place
  such a value names behind a reference or a box at `p` or in it is read,
  and that value is what it points to from then on (`Walk::detach`), as
  many references deep as `old(..)` keeps (`ENTRY_DEPTH`; below, what
  isn't known). That's what a box moved out holds, which only it can write
  (R2), and what a shared reference points to, which can't change while
  it's borrowed (R1); a `&mut` moved out is written only through itself.
  A place the value names that isn't behind a reference or a box at `p`,
  `x` of a temporary's `&mut x`, or `(*b).r` when `(*b).r` is written, is
  still the place written. And no variable's value names a place: what's
  behind a reference or a box it's given is put at its own place, `*w`,
  read when it's given, a box's too since 0.126.1, which is what the box
  holds then (R6 makes it so until it's read).

The tests are `tests/t/reference_result_measure.t`,
`reference_result_module.t`, `reference_result_box.t` and
`reference_join.t`, each failing on 0.123.0; `tests/generated/
reference_results.rs`, nine ways of getting a reference or a box (a
function, a method, `unwrap`, a `match`, a struct's field, a generic
function, a box, one in a struct, one in an `Option`) read five ways
(straight, after `let`, given to a function, a field, in a closure), and a
box written or lent between, refused; and
`err_soundness_reference_result_*.t`: a box a call gives, written, lent
`&mut` to a function and to a method, held in a struct and in an `Option`;
and a reference a call gives in one branch and not in the other, or
replaced in one, or borrowed in one of a place nothing's known of. Each was
checked accepted without the write or with both branches alike.
Retrospective 25 added `tests/t/err_soundness_moved_then_rebound.t`, a box
moved into a tuple, an argument and an `if`'s operand, a struct holding
one, a shared reference and a struct holding one, each accepted on 0.126.0
and wrong when run; `moved_box_keeps.t`; and `tests/generated/rebound.rs`,
six such values × six ways of holding one (a tuple's field, a struct's, an
array's element, an argument, a scrutinee, a closure's capture) × three
ways of giving the variable its new value (in a block, in both arms of an
`if`, in a loop), each printing the old value under the oracle, refused
where it needs the new one and, where the walk follows what's held,
accepted where it needs the old. With `detach` taken out, all three of its
tests fail, the oracle firing in some.

## And a `use` a refinement reads

A trait whose `use` put it in scope only for a measure in a refinement,
`use shape::Shaped as _;` for `s.size()` in a function's result, was
warned of as an unused import: the walk found the measure without marking
the `use` used. It marks it now (`tests/t/import_used_by_refinement.t`).

## What it doesn't do

- **A `&mut` a call gives** says nothing of what it points to, nor can its
  function prove a measure of it, when it gives back its parameter: that
  lends `*m`, which forgets what's known of it.
- **What its type says of an enum** behind a reference, as that a variant
  that can't hold a value isn't the one it is, is said once, where its
  parts are made, as of every enum's value (`enum_parts`): a path that
  reads it made on another doesn't know it (R5 says it again of structs).

## Decisions

- **D1 (Claude's): at every value nothing's known of, not only a call's
  result.** A reference in a struct or an `Option` a call gives, and one a
  pattern takes out of it, is the same reference; knowing what's behind it
  in one and not the others would make where a refinement is known depend
  on how the value was got.
- **D2 (Claude's): shared references and boxes, not `&mut`s.** Neither is
  written but through itself (R1, R2); a `&mut` is, while it lives, and
  nothing that needs it is written yet.
- **D3 (Claude's): made when read, not with the reference.** Made with
  it, the value behind every reference and box a call gives is made
  whether it's read or not, and in each variant of an enum that holds
  one: t-fmt's check went from 6 s to 43 (R3).

## Exercises

1. Why must R1 rule out a measure that reads what's in a cell? Write a
   cell whose value a measure could read, and the program that would then
   be accepted and wrong.
2. A box in a temporary is spent once something's written through it.
   Write the MIR that would read through it after, and say which part of
   the language would have to produce it.
3. R6 reads what a value held points to before its variable is written.
   Why not when it's moved out instead? Find a value held that points
   behind a variable it wasn't moved out of, which moving would miss.
4. `enum Expr { Num(i64), Neg(Box<Expr>), Add(Box<Expr>, Box<Expr>) }`:
   how many values would making what a call's `Box<Expr>` points to make,
   if every box in it were made too, down to where `Expr` repeats? With
   `Stmt` holding `Box<Expr>` and `Expr` holding `Box<Stmt>`? Which does
   reading it make?

## Reading

- John C. Reynolds, *Separation Logic: A Logic for Shared Mutable Data
  Structures* (LICS 2002): a fact about what a pointer points to holds as
  long as nothing writes there, which a shared borrow promises.
- Ralf Jung et al., *RustBelt* (POPL 2018), on shared references as
  read-only for as long as they live, and on `UnsafeCell` as the one
  exception (R1).
