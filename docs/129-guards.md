# Step 129: guards on `match` arms, and `&` in patterns

Code: `Arm::guard` and `PatternKind::Ref` (`src/ast.rs`), read by
`arm_guard` and `pat_atom` (`src/parser.rs`); a guard's checking,
`Checker::guard` and `Local::in_guard` (`src/check/patterns.rs`,
`src/check.rs`); what's exhaustive, `exhaust::redundant`'s `guarded`; and
how a `match` with guards runs, `match_into`, `guard` and `guard_views`
(`src/borrowck/build.rs`), with what's refused in a guard
(`src/borrowck/moves.rs`).

Advent of Code's fifth day, in t-aoc26, presses a calculator's buttons,
and wrote an arm for appending digits to a display of 0 as
`Button::Append(digits) if value == 0 => ..`: "expected `=>`, found
`if`". Its seventh looks up a `Map` of locations and wrote
`Some(&Location::Resolved(point))` for what `get` gives: "expected a
pattern, found `&`". Both are Rust's, and now T's.

An arm can have a guard, after its pattern: a condition that must hold
too, for the arm to run.

```rust
use alloc::string::String;
use core::num::checked_mul;

#[derive(Copy, Discard)]
enum Button<'a> { Append(&'a str), Multiply(u64) }

/// The display after `button` is pressed on `value`, if it fits.
fn press(button: Button<'_>, value: u64) -> Option<u64> with alloc {
    match button {
        // On 0, the digits are the whole display.
        Button::Append(digits) if value == 0 => digits.parse::<u64>().ok(),
        Button::Append(digits) => {
            let mut display = String::of(&value);
            display.push_str(digits);
            display.as_str().parse::<u64>().ok()
        },
        Button::Multiply(n) => checked_mul(value, n),
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    out.line(&press(Button::Append("07"), 0).unwrap_or(1))?;  // expect: 7
    out.line(&press(Button::Append("07"), 12).unwrap_or(1))?; // expect: 1207
    out.line(&press(Button::Multiply(3), 12).unwrap_or(1))?;  // expect: 36
    Ok(())
}
```

The arms are tried in order, as ever: the first whose pattern matches and
whose guard holds runs. Where a guard doesn't hold, the arms after it are
tried, the next with the same pattern among them.

And `&p` is a pattern of a reference, `&mut p` of a `&mut`, matching what
it points to with `p`:

```rust
use alloc::map::Map;

#[derive(Copy, Discard)]
enum Location<'a> { Pending(&'a str), Resolved((i64, i64)) }

/// Where `name` is, if it's been worked out.
fn known<'a>(locations: &Map<&'a str, Location<'a>>, name: &'a str) -> Option<(i64, i64)> {
    match locations.get(&name) {
        Some(&Location::Resolved(point)) => Some(point),
        Some(&Location::Pending(_)) | None => None,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> with alloc {
    let mut out = os.stdout;
    let mut locations = Map::new();
    locations.insert("SHOVEL", Location::Resolved((3, -1)));
    locations.insert("TORCH", Location::Pending("SHOVEL + 1,0"));
    out.line(&known(&locations, "SHOVEL").is_some())?; // expect: true
    out.line(&known(&locations, "TORCH").is_some())?;  // expect: false
    Ok(())
}
```

Without the `&`, `Some(Location::Resolved(point))` matched already,
looking through the reference (match ergonomics, docs/05-ownership.md), and bound
`point` as a `&(i64, i64)`. With it, `point` is the pair, copied.

## A guard is a chain

A guard is what an `if` tests: a `bool`, or a chain of conditions joined
by `&&`, some of them `let`s (docs/100-patterns.md). What a `let` binds is
there in the conditions after it and in the arm:

```rust
fn pick(a: [u8; 4], i: Option<usize>, j: Option<usize>) -> u8 with {} {
    match i {
        Some(i) if let Some(j) = j && i < 4 && j < 4 => a[i] / 2 + a[j] / 2,
        Some(i) if i < 4 => a[i],
        _ => 0,
    }
}

fn main(os: std::Os) -> Result<(), std::io::Error> {
    let mut out = os.stdout;
    let a = [1u8, 2, 3, 4];
    out.line(&pick(a, Some(3), Some(1)))?; // expect: 3
    out.line(&pick(a, Some(3), None))?;    // expect: 4
    out.line(&pick(a, Some(9), None))?;    // expect: 0
    Ok(())
}
```

What a guard proves, its arm knows: `a[i]` is in bounds where `i < 4`
held, in a function that can't panic. The arms after it know only that
the guard didn't hold or the pattern didn't match, which says nothing of
`i`:

```rust,error
fn at(a: [u8; 4], i: Option<usize>) -> u8 with {} {
    match i {
        Some(i) if i < 4 => a[i],
        Some(i) => a[i],
        None => 0,
    }
}
// error: can't prove `i < self.len()` for argument `i` of `index`
```

What a guard does is its function's, as any expression's: a guard that
may panic, `10 / x > 1`, makes a function that says `with {}` an error.

## What a guard can do with what's matched

A guard reads what the arm's pattern binds where it is, in the value
matched, as through a `&`: it can copy it, compare it, borrow it and call
a method that takes `&self`. It can't move it, assign it, or borrow it as
`&mut`, and what a `&mut` binds is a `&` there. The arm's own bindings are
made once the guard holds, so a pattern that moves a `String` out of the
value moves it in the arm, not before:

```rust,error
use alloc::string::String;

fn take(s: String) -> bool { s.len() > 2 }

fn f(o: Option<String>) -> usize {
    match o {
        Some(s) if take(s) => 1,
        Some(s) => s.len(),
        None => 0,
    }
}
// error: cannot move `s` in its arm's guard: what the pattern binds is only read there, as it's bound once the guard holds
```

Here the second arm needs the `String` whole where the first's guard
didn't hold. And a guard can't change the value matched at all, through
any name, a closure or a `&mut` made before the `match`, while it can
change anything else:

```rust,error
fn f(mut o: Option<u8>) -> u8 {
    match o {
        None => 0,
        Some(x) if {
            o = None;
            x > 3
        } => x,
        Some(x) => x + 1,
    }
}
// error: cannot assign to `o` while `o` is borrowed
```

The note under that error says by what: "by the `match`, so that none of
its guards can change what it matches". Were it allowed, the last arm
would be tried on a `None`, which it doesn't cover.

## What's exhaustive

An arm with a guard covers nothing, whatever its guard: whether it
matches is up to a condition the checker doesn't try to prove. So the
arms without one must cover every value, as without guards:

```rust,error
fn sign(o: Option<i8>) -> i8 {
    match o {
        Some(x) if x > 0 => 1,
        Some(x) if x <= 0 => -1,
        None => 0,
    }
}
// error: non-exhaustive `match`: `Option::Some(_)` not covered, as an arm with a guard covers nothing
```

The last of them is written without its guard, `Some(_) => -1`. An arm
with a guard is still unreachable where the arms above it cover what it
matches, and is warned of; it makes none of the arms after it so.

## `&` in a pattern

`&p` matches a value whose type is a `&T`, and `&mut p` one of a `&mut
T`, in the type as it's written, also below a reference the pattern looks
through: `Some(&x)` of an `&Option<&u8>`. What `p` binds is bound by
value, copied out from behind the reference, so it must be `Copy`; to
bind a reference, leave out the `&`. One of the other kind is refused,
with what to write, and so is a `&` where the value is no reference:

```rust,error
fn first(o: &Option<u8>) -> u8 {
    match o {
        Some(&x) => x,
        None => 0,
    }
}
// error: this pattern matches a `&` reference, but the value is `u8`: the pattern looks through a reference already, to get to it, so what it binds there is a reference; leave out the `&`
```

`&&p` is `&(&p)`, and `&(mut x)` a `&` of a variable that's `mut`, as
`&mut x` is a `&mut`'s. A `&` is a pattern wherever any is, a `let`'s, a
`for`'s or a closure's parameter's: `for &(x, y) in pairs.iter()`.

## How it runs

The checker's MIR has one test of a value, `Term::Match`, whose arms have
no guards; a `match` with guards is several, one after another. Its arms
are cut into runs, each ending with an arm that has a guard: the run's
patterns are one `Term::Match`, with a last arm, `_`, to the next run.
Where an arm's pattern matches, its guard runs, and where it doesn't
hold, goes to the next run too:

```text
match o {                       bb0: match o { Some(_) => bb1, _ => bb2 }
    Some(x) if x > 3 => a,      bb1: if (*(o as Some).0) > 3 { x = ..; a } else { goto bb2 }
    Some(x) => b,               bb2: match o { Some(_) => bb3, None => bb4 }
    None => c,
}
```

In a guard, a name the pattern binds is a view: a shared borrow of the
place it binds, `g = &(o as Some).0`, which `x` is read through, `*g`, or
which it is, where the binding is by reference. The arm's bindings are
made once the guard holds, from those places, as in an arm without one.

Before the first run, the `match` takes a shared borrow of the place it
matches, which each guard reads at its end, whether it held or not. So
while any guard may still run, the value is borrowed (lemma G2), as
rustc's "fake borrows" do. And where the place is found through a
reference or a box, `*r` or `*s.r`, it takes a *shallow* borrow of each,
`r`, or `s` and `s.r`: of the place alone, not what it points to, so a
guard can read `r` and change what else `s` points to, but can't point
`r` at another value. Without it, the next run would test that value,
and the arm bind from it once its guard held:

```rust,error
#[derive(Copy, Discard)]
enum E<'a> { P(&'a u64), Q(usize) }

fn f<'a>(a: &E<'a>, b: &E<'a>) -> u64 {
    let mut r = a;
    match *r {
        E::Q(_) => 0,
        E::P(x) if {
            r = b;
            true
        } => *x,
        E::P(_) => 1,
    }
}

fn main() {
    let v = 7u64;
    let _ = f(&E::P(&v), &E::Q(4096));
}
// error: cannot assign to `r` while `r` is borrowed
```

0.137.0 and 0.138.0 took it, and `*x` read address 4096
(retrospective 29).

A guard's temporaries, and what its `let`s bind, are its arm's: dropped
at its end, or on the way to the next run where a condition after them
doesn't hold.

## Why it's sound

- **G1 (a guard only reads what the arm binds).** In a guard each name
  the pattern binds is read through a shared borrow of its place (a view),
  and the checker types it as a variable that isn't `mut`, with a `&mut`
  binding's type as `&`. So a move of it is a move from behind a
  reference, and an assignment to it or through it, or a `&mut` of it, is
  of what's behind a `&`: each refused, by the borrow checker's own rules,
  with the guard's message (`err_soundness_guard_moves_binding.t`,
  `err_guard_assigns_binding.t`,
  `err_soundness_guard_changes_through_mut.t`). The views' borrows end
  with the guard. So what the arm binds, once it holds, is what the
  pattern matched, bound as it would be without a guard: a value that
  isn't `Copy` is moved once, in the arm.
- **G2 (no guard changes what's matched).** The `match`'s shared borrow
  of the place it matches is made before the first run and read at the
  end of every guard, on both of its edges, so by the borrow checker's
  liveness it's live everywhere a guard runs. Anything that changes the
  place, an assignment to it or into it, a move out of it, a `&mut` of it
  (a closure that assigns it holds one), conflicts with it and is
  refused (`err_soundness_guard_changes_scrutinee.t`,
  `err_soundness_guard_closure_changes_scrutinee.t`); a `&mut` made
  before the `match` and used in a guard is live where the `match` reads
  the place, which conflicts with it
  (`err_soundness_guard_changes_through_alias.t`). Nor can a guard change
  which place it is: each reference or box the place is found through,
  each prefix of it before a `*`, is borrowed too, shallow, for as long
  (`Loan::shallow`), so giving it or a place it's in a new value, moving
  it or lending it `&mut` is refused
  (`err_soundness_guard_repoints.t`, `..._field.t`, `..._deref.t`,
  `..._whole.t`). A deep borrow of `*r` alone lets `r = b` through, as it
  should where nothing finds the place through `r` again: what's
  borrowed stays where it is. The one thing in T
  that changes behind a `&`, `core::cell::Unsafe`, keeps its value in a
  field private to `core::cell` (lemma U1 of docs/46-unsafe-cell.md), so
  no pattern can test it. So every run tests the value the first did.
- **G3 (the runs are the `match`).** By G2, a value reaches a run having
  matched no arm before it without a guard, and for each arm before it
  with one, either not matched its pattern or not had its guard hold: it's
  tried on the arms in order, and the first whose pattern matches and
  whose guard holds runs, as the `match` says. The arms without guards
  cover every value (the checker's exhaustiveness, which counts only
  them), so a value that reaches the last run matches one of its arms:
  its `Term::Match` needs no `_`, and where the last arm has a guard, the
  edge where it doesn't hold is never taken, `Term::Unreachable`, which
  the C compiler may assume. The guarded rows are checked against the
  rows above them for usefulness, so a warning that one is unreachable
  is right, and they're never added, so no row after one is thought
  unreachable for it.
- **G4 (what an arm knows).** The refinement walk follows the MIR's
  edges: a guarded arm's block is reached only by the edges where each
  condition held, and the arms after it by the edges where one didn't, or
  by the run's `_`, which says nothing. So nothing an arm assumes comes
  from a guard that may not have held (`err_soundness_guard_arms_after.t`).
  What the arm knows of the bindings, from the guard's views, is of the
  places the arm then binds from, unchanged by G1 and G2.
- **G5 (what a guard binds is dropped or used up).** A guard's `let`
  binds in the arm's scope, and its temporaries are the arm's; where a
  condition after them fails, the way to the next run ends each, so a
  value that isn't `Discard` and isn't used up there is refused, as in an
  `if`'s chain (`err_guard_let_linear.t`). What a guard's `let` borrows of
  what's matched is a borrow of the matched value, which the arm then
  can't move out of while it's used (`err_guard_let_borrow_moved.t`).
- **R1 (`&` patterns).** `&p` is checked against a type that's `&T`,
  `&mut p` against one that's `&mut T`, and `p` against `T`; in the MIR
  it's `p` of the place `*r` (`Pat::Deref`), read in place. A by-value
  binding below it copies from behind the reference, so it's refused
  where the value isn't `Copy`, by the borrow checker's rule for a move
  from behind a reference (`err_ref_pattern_moves.t`); no `&mut` is made,
  so no alias. What's exhaustive looks through it, as a reference has one
  value of its shape (`err_ref_pattern_exhaustive.t`).

A measure's `match` says which variant a value is, which the logic knows
of a value by its tag; an arm's guard would say more, so a measure's arms
can't have one (`err_guard_in_measure.t`).

## Tests

`tests/t/match_guards.t` has day five's arms, the order guards run in
and which arm runs (a guard that writes to a log), chains, a guard's
`let` of a value dropped where the guard fails, a guard in a loop, `|`
with a guard, a `match` with guards in a guard, a guard through a `&mut`
binding, a `return` from a guard, a `List` read in place through a reference, and a
linear value read in a guard and used up in its arm. `guard_refines.t` has what a guard
proves in its arm; `ref_patterns.t` day seven's lookup, `&` in a `for`,
a closure's parameter, a `let`, `&mut`, `&&` and `&(mut x)`, and below a
reference looked through. `warn_guard_unreachable.t` has a guarded arm
that's unreachable, and one that makes no arm after it so. The refusals
are each lemma's files above, with `err_guard_effects.t`,
`err_guard_exhaustive.t`, `err_ref_pattern_not_ref.t`,
`err_ref_pattern_mut_mismatch.t` and `err_ref_pattern_under_peel.t`.

Each of these mutations fails them: no shared borrow of what's matched
(`err_soundness_guard_changes_scrutinee.t` and the closure's; the
alias's fails without it, as the `&mut` is live where the `match` reads
what it matches); no shallow borrow of what it's found through, or of the
outermost only (the `repoints` files), a shallow one that clashes only
with the place itself, not one it's in (`..._whole.t`), or with
everything behind it too (`match_guards.t`); the guard's views by value, bound before the guard
(`err_soundness_guard_moves_binding.t`,
`err_soundness_guard_changes_through_mut.t` and three more); a `&mut`
binding a `&mut` in the guard's types
(`err_guard_mut_binding_is_shared.t`, alone: the borrow checker refuses
what it would let through, with the guard's message); guarded rows
counted as covering (`err_guard_exhaustive.t`); the guard's edges
swapped (`match_guards.t`, `guard_refines.t`); a measure's guard let
through (`err_guard_in_measure.t`); and `&` and `&mut` taken for each
other (`err_ref_pattern_mut_mismatch.t`).

## What it doesn't do

- **Guards that cover together.** `Some(x) if x > 0` and `Some(x) if x
  <= 0` cover every `Some`, which the logic could prove; the owner chose
  that a guard never counts (D3), as a guard can be any `bool`, and an
  arm that the checker counts only sometimes is a surprise.
- **Moving in a guard.** Rust's guards read their bindings by reference
  too; one that wants a value it can move binds it in the arm.
- **Binding a reference below a `&`.** Rust 2024 lets `&` and `ref` say
  how each binding below is bound; T has no `ref`, and below a `&` every
  binding is by value. To bind a reference, leave out the `&`.
- **Patterns of what a pointer owns.** `box p`, or a `String` matched as
  a `&str`'s literal, Rust's deref patterns.
- **A guard's `let` that always matches.** `if let x = e` is a `let` with
  extra steps; it isn't warned of, in a guard as in an `if`.

## Decisions

- **D1 (owner's): a guard reads, in place.** It reads the arm's bindings
  as through `&`, and no guard changes what's matched: Rust's rule, which
  keeps every arm after a guard tried on the value the `match` was.
- **D2 (owner's): a guard is a chain**, as an `if`'s and a `while`'s are
  (step 100's D1), its `let`s' bindings there in the conditions after
  them and the arm.
- **D3 (owner's): a guarded arm never counts toward what's exhaustive**,
  as a const's pattern doesn't (step 100's D3).
- **D4 (owner's): `&` is a reference in the type.** `&p` matches a `&T`,
  `&mut p` a `&mut T`, also below a reference looked through, and binds
  by value below (Rust 2021's rule).
- **D5 (Claude's): runs of arms, not a decision tree.** Each run is the
  `Term::Match` an unguarded `match` was, so what reads one (the
  refinement walk, the borrow checker, the C backend and the interpreter)
  reads them unchanged. A tree would test a value once for all arms, as
  rustc does; the runs test it again after a guard that fails, which only
  costs where there are guards.
- **D6 (Claude's): views, not copies.** A by-value binding of a `Copy`
  value could be copied into the guard; a view reads the value where it
  is for every type, so one rule (G1) holds for all, and a `String`
  compared in a guard isn't copied.
- **D7 (Claude's): a guard's temporaries are its arm's**, so a guard's
  `let` can bind a reference into one and the arm use it.

## Exercises

1. Lower `match o { Some(x) if x > 1 => a, None => b, Some(_) => c }`
   into runs. Which run has a `_` to the next, and which edge is
   `Term::Unreachable`, if any?
2. Take away the shared borrow of what's matched, and write a guard that
   makes the last run's `Term::Match` meet a value it has no arm for.
   What would the C do?
3. Why are a guard's views read through, rather than the value copied
   into a fresh variable for the guard, for a `u8`? What would a guard
   that calls a method taking `&self` see of a copy?
4. Why does `&p` bind by value below? What would `Some(&s)` of an
   `Option<&String>` mean if it bound `s` by reference, and what would it
   add over `Some(s)`?

## Reading

- The Rust Reference, "Match guards" and "Reference patterns".
- rustc's match lowering, in the rustc dev guide ("MIR construction"),
  and its fake borrows, which keep a guard from changing what's matched.
- Luc Maranget, *Warnings for pattern matching* (JFP, 2007): usefulness,
  and why a guarded row is checked but not added.
- OCaml's `when` and Haskell's guards, which read the bindings the same
  way and count toward nothing.
