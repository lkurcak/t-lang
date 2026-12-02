# Retrospective 23

Probe step 109's relaxed rules with fresh eyes (a place lent whole to `&mut X`, lends framed
by the types they write, monomials in the logic), steps 110 and 111, and the process (CI's
times, how long pull requests waited, what CI caught that a local run didn't).

## What writing `alloc/map.t` was refused (step 111)

A B-tree with no `unsafe` was the biggest library written in T against `&mut`s into a tree.
Each was written around, with a comment that says so. Each should be accepted, or refused
with a message that says why it must be.

1. **An `if` that picks between two `&mut` places gives a reference with a refinement**, so
   a `&mut` through it is refused (on 0.118.0):

   ```text
   fn e(x: &mut Node) with {} {
       let first = &mut x.first;
       let Some((before, _from)) = x.pairs.as_mut_slice().split_at_mut(1) else { return };
       let left: &mut Option<Box<Node>> = if before.len() == 0 { first } else { &mut before[0].right };
       match left {
           Some(l) => { let _ = l.pairs.pop(); }
           // error: can't borrow `l.pairs` as `&mut`: it's in `l`, whose type has a
           // refinement, which a write through the reference could break
           None => {}
       }
   }
   ```

   Neither branch alone is refused. `Node` is `{ first: Option<Box<Node>>, pairs:
   List<Pair> }`, `Pair` is `{ key: u8, right: Option<Box<Node>> }`, neither refined: the
   join seems to give the reference a refinement of its own (which branch it was?).
2. **Two `&mut`s that one tuple pattern binds aren't known apart**: `match (left, &mut
   p.right) { (Some(l), Some(r)) => .. }`, and then a lend of `p.key` drops what's known of
   `r`, so a `push` onto `r.pairs` after checking it has room may allocate. With `l`,
   `p.key`, `p.value` and `r` four parameters of a function, it checks.
3. **A function whose result is a `&mut` an `if` picks**, `if k == 0 { &mut n.first } else
   { &mut n.pairs.index_mut(k - 1).right }`, says "can't prove what's declared (one of the
   values the call has of its type) of what may be written through the result"
   (`src/check/refine/targs.rs`). Returning the first with `return` and the second at the
   end checks, so the rule tells an `if`'s value from a `return`'s where it shouldn't.
4. **An `ensures` about `n` can't be proven of a function whose result could write a
   `Node`** (the type-based framing of a result's writes), and a parameter whose refinement
   names `n` brings in the same rule, so `slot(n, i: { i: usize | i <= n.pairs.len() })`
   had to take a plain `usize` and clamp it.

Two more that are known: a borrow returned from one branch of a loop and not the other
(NLL's case 3, which Polonius accepts) made `put` check with a shared borrow first and
rebind only on the way down, and dropping a generic key at a `return` while a loan is live
counts as a use, so `put` drops it before the borrow.

The interpreter's oracle was wrong too, fixed in step 111: it measured a postcondition's
field of a `&mut` parameter's field at the call. Look for other places the oracle measures
a path whose root changes.

## What CI caught that a local run didn't (step 111)

`clippy::manual_is_multiple_of` in a test's Rust code: CI runs stable clippy (1.100) with
`--all-features -D warnings`, and the local toolchain is nightly, whose clippy didn't flag
it. `rustup run stable cargo clippy --workspace --all-targets --all-features --locked -- -D
warnings` is what CI runs.
