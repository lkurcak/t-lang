# Step 115: a field through a call is a place

Code: `Typed::is_place` (`src/check/typed.rs`), which the assignment's
check (`src/check/expr.rs`) and a `let`'s borrow (`Builder::let_stmt`,
`src/borrowck/build.rs`) ask; `Walk::mut_refused`
(`src/check/refine/mir.rs`), for a place lent to a call that the walk
can't name; and `Builder::held`, which messages write such a place's
temporary as.

A field of a reference is a field of what it points to: `p.x` for `p:
&Point` is `(*p).x` (docs/05-ownership.md). Until now that held only where
`p` was a variable. Of a call that gives a reference, the field was no
place, so t-fmt couldn't write what Rust would (its `FRICTION.md`), and a
`let` that borrowed it borrowed a copy (retrospective 23):

```text
fn module<'a>(p: &'a mut Prog, i: usize) -> &'a mut Mod with panic { .. }

module(prog, i).doc = Some(doc);
// error, on 0.122: can't assign to this: only to a variable, a field, or
// what `*` points to

let r = &mut module(prog, i).uses;
*r = 7; // on 0.122, wrote 7 to a copy of `uses`, which nothing read again
```

Both are the field now, as `(*module(prog, i)).doc` already was:

```rust
use alloc::list::List;

#[derive(Discard)]
struct Mod { uses: u8, doc: Option<u8> }

#[derive(Discard)]
struct Prog { mods: List<Mod> }

fn module<'a>(p: &'a mut Prog, i: usize) -> &'a mut Mod with panic { p.mods.get_mut(i).unwrap() }

fn uses(p: &Prog, i: usize) -> u8 with panic { p.mods.get(i).unwrap().uses }

fn main(os: std::Os) -> Result<(), std::io::Error> with {alloc, panic} {
    let mut out = os.stdout;
    let mut prog = Prog { mods: List::new() };
    prog.mods.push(Mod { uses: 0, doc: None });
    module(&mut prog, 0).doc = Some(4);
    module(&mut prog, 0).uses += 2;
    out.line(&uses(&prog, 0))?; // expect: 2
    let r = &mut module(&mut prog, 0).uses;
    *r = 7;
    out.line(&uses(&prog, 0))?; // expect: 7
    prog.mods.get_mut(0).unwrap().uses = 9;
    out.line(&uses(&prog, 0))?; // expect: 9
    Ok(())
}
```

## A place, whatever the reference is of

An expression is a *place* if it names where a value is: a variable, what
a `*` points to, or a field of a place. Now also a field through a
reference or a box, of any expression: `e.x`, where `e` gives a `&mut S`,
is `(*e).x`, the `x` of the `S` that `e` points to, as Rust has it. Which
it is needs `e`'s type, so the checker says, once it's found the field
(`Typed::is_place`); it was a rule of the syntax alone, which a call
never met.

A place can be assigned to, and a `let` that borrows one borrows it, where
the borrow of a value borrows a temporary holding it. So `let r = &mut
module(&mut prog, 0).uses;` is `prog`'s `uses`, and `prog` is borrowed for
as long as `r` is used:

```rust,error
#[derive(Discard)]
struct P { a: u8 }

fn get(p: &mut P) -> &mut P { p }

fn main() {
    let mut p = P { a: 1 };
    let r = &mut get(&mut p).a;
    let q = p; // error: cannot move out of `p` while `p` is mutably borrowed
    *r = 7;
    let _ = q.a;
}
```

The rest of the program already took it so: a field through a call lent
to a function, `set(&mut get(&mut p).a)`, or a method's receiver,
`get(&mut p).a.bump()`, was the field. Only an assignment refused it and
a `let` copied it.

A field of a value that isn't a reference or a box is still no place.
What's assigned to it would go with the value, at the end of the
statement:

```rust,error
#[derive(Discard)]
struct P { a: u8 }

fn make() -> P { P { a: 1 } }

fn main() {
    make().a = 2;
    // error: can't assign to a field of a temporary value, which is dropped at the end of the statement
}
```

And a box a call gives is a temporary, gone at the end of the `let`,
as `&*Box::new(1)`'s is (`err_borrow_temp.t`):

```rust,error
use alloc::boxed::Box;

#[derive(Discard)]
struct P { a: u8 }

fn make() -> Box<P> with alloc { Box::new(P { a: 1 }) }

fn main() with alloc {
    let r = &mut make().a;
    *r = 2; // error: a temporary value is dropped here while still borrowed
}
```

A write through a `&` is refused as anywhere, and the message names the
call:

```rust,error
#[derive(Discard)]
struct P { a: u8 }

fn get(p: &P) -> &P { p }

fn main() {
    let p = P { a: 1 };
    get(&p).a = 2;
    // error: cannot assign to `get(&p).a`: it's behind a `&` reference, `get(&p)`
}
```

## Refined fields, lent to a call

A refined field lent `&mut` straight to a call is proved again after the
call, at its place: `set(&mut p.a, 3)` may write anything its parameter's
type allows, and what it leaves must have `a`'s refinement. Through a
call's reference the walk has no place to prove it of, so step 63 refused
such a lend unless the field's refinement was carried in its type's
arguments (lemma W4 of docs/63-what-is-declared.md). That refused
`set(&mut get(&mut p).a, 3)` even where `set` takes a `&mut { v: u8 | v <
5 }`, which the field's own `{ v: u8 | v < 5 }` is, while `let m =
get(&mut p); set(&mut m.a, 3);` was accepted.

Since step 67 a reference to a field whose refinement is about it alone
says that refinement (D6 of docs/67-refinement-aliases.md). So such a lend
is a `&mut` like any other: the call must keep what it says, as its
parameter's type does, and nothing need be proved after:

```rust
#[derive(Discard)]
struct P { a: { v: u8 | v < 5 } }

fn get(p: &mut P) -> &mut P { p }

fn set(x: &mut { v: u8 | v < 5 }, v: { v: u8 | v < 5 }) { *x = v }

fn need(v: { v: u8 | v < 5 }) -> u8 { v }

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let mut p = P { a: 1 };
    set(&mut get(&mut p).a, 3);
    out.line(&need(p.a))?; // expect: 3
    Ok(())
}
```

A call whose parameter says less is refused at the call:

```rust,error
#[derive(Discard)]
struct P { a: { v: u8 | v < 5 } }

fn get(p: &mut P) -> &mut P { p }

fn bad(x: &mut u8) { *x = 7 }

fn main() {
    let mut p = P { a: 1 };
    bad(&mut get(&mut p).a);
    // error: can't prove `v < 5` of what `bad` may write behind argument `x`
}
```

A field whose refinement is about another field too is still refused, as
`&mut r.hi` is outside a call: the reference can't say how `hi` relates to
`lo`, and nothing proves it again.

## Why it's sound

- **Lemma P1 (one lowering).** `e.x` with `k` references and boxes looked
  through is lowered to the MIR place `(*..*t).x`, `t` the temporary
  holding `e`'s value, wherever it's used as a place: as an operand, a
  receiver, a borrow given to a call (`Builder::place`, since step 5).
  That's the MIR of `(*..*e).x`, which was a place already. The two
  places that asked the syntax instead, the assignment's check and a
  `let`'s borrow, ask `Typed::is_place` now, which says a field looked
  through a reference or a box is one. So `get(q).x = v` and `let r =
  &mut get(q).x` are lowered to what `(*get(q)).x = v` and `let r = &mut
  (*get(q)).x` were, which the borrow checker and the refinement walk
  checked as they check every place; and the interpreter and the C
  backend run that MIR. Nothing new is checked or run, only reached.
- **Lemma P2 (the borrow is the call's).** A borrow of `(*t).x`, `t` a
  `&'a mut S`, is a reborrow through `t`: `'a` outlives it (`relate`), so
  the loan a call's `&mut q` made lasts as long as the borrow is used.
  `t` going out of scope at the end of the statement ends no loan, as
  dropping a reference touches nothing it points to (NLL). Through a box,
  `x` is in what `t` owns, so `t`'s drop is a use of it, refused while
  it's borrowed.
- **Lemma P3 (nothing stale).** What's known of `q` is forgotten when a
  call it's lent to returns (docs/69-loans.md), and `t`, a temporary, is
  a value, not a place (docs/65): a write through `(*t).x` must have
  what's declared there (lemma W2 of docs/63), and teaches nothing of
  `q`, which nothing can read while the loan lives.
- **Lemma W4, as now (a lend the walk can't name).** A place lent
  straight to a call-scoped `&mut` is excused from what's declared there
  only if the walk can name it, to prove it again after the call (step
  30). One it can't name, of a temporary or behind a reference a call
  gave, is lent as any `&mut` is: refused if a refinement about it isn't
  about it alone (`RefinedFields::refused`), which no reference can say;
  otherwise the reference says the field's refinement (`field_decl`, D6
  of docs/67), and the call's check of what the callee may write at an
  invariant position (`instantiate`) holds the callee's parameter to it.
  A temporary's destructor reads what the call left, which has it.

The tests are `tests/t/place_through_call.t`, `temporary_field_lent.t`,
`err_*through_call*.t`, `err_assign_value_field.t` and
`err_soundness_lent_through_call_*.t`, and the generated family
`tests/generated/places.rs`: a reference got five ways (a function, a
method, `unwrap`, a `&mut` to a box, a field after it), the place written
three ways (`get(&mut p).a`, `(*get(&mut p)).a`, `m.a` after `let m`),
used eight ways (assigned, `+=`, borrowed by a `let`, lent to a call that
says the refinement and to one that doesn't, a `&mut self` method,
matched by reference, read), each printing the same; and with `a`
refined, each writing what's declared there, under the interpreter's
oracle. Each rule was switched off in turn, and a test failed each time.

## What it doesn't do

- **Temporaries a borrowed place is in** aren't kept for the block, as
  Rust keeps them (*temporary lifetime extension*): `let r = &mut
  make().a`, of a `make` that gives a box, is refused, as `&*Box::new(1)`
  is. Only a `let`'s borrow of a value is kept, `let r = &make_p();`.
- **An assignment into a box a call gives**, `make().a = 2` where `make`
  gives a `Box<P>`, is accepted, as `*Box::new(1) = 2` is, and what's
  assigned goes with the box. Rust accepts it too; a lint could say so.

## Decisions

- **D1 (Claude's, the backlog's "as in Rust"): a field through a
  reference or a box of any expression is a place.** It's what docs/05
  said a field of a reference is; the syntax-only rule was an oversight,
  not a choice.
- **D2 (Claude's): no lifetime extension of a place's temporary.** One
  rule, of a `let`'s `&` of a value, as step 5 had it: Rust's extension
  reaches through fields, `*`s and indexes, and for what it adds (a box a
  call gives, kept for the block) a `let` of the box says it plainly.
- **D3 (Claude's): a lend the walk can't name is any `&mut`.** Rather than
  refusing a refined field lent through a call's reference unless its
  refinement is carried, as step 63 did before references said a field's
  own refinement: `get(p).a` and `m.a` after `let m = get(p)` mean the
  same, and so does what's accepted of them, but for what's proved after
  the call, which only a place the walk names has.

## Exercises

1. `let r = &get(&mut p).a;` borrows `p` mutably for as long as `r` is
   used, though `r` is a `&`. Why? What would `get_ref(&p)` change?
2. Why is `make().a = 2` refused for a `make` that gives a `P`, but
   accepted for one that gives a `Box<P>`? Write the lint that would
   refuse both, and say what it must not refuse (`*get(q) = v`).
3. `set(&mut get(&mut p).a, 3)` is accepted where `set` takes `&mut { v:
   u8 | v < 5 }`. Give `set` a `&mut { v: u8 | v < 9 }` instead: which
   check refuses it, and why must it?
4. With `struct R { lo: u8, hi: { h: u8 | h >= lo } }` and a `set` that
   `ensures *x == v`, `set(&mut r.hi, 9)` is accepted, but `set(&mut
   get(&mut r).hi, 9)` isn't. Why?

## Reading

- The Rust Reference, *Expressions*: place expressions and value
  expressions, and *Temporary lifetime extension*, the rule D2 leaves
  out.
- Niko Matsakis, *Non-lexical lifetimes* (RFC 2094): why dropping a
  reference ends no borrow made through it (lemma P2).
